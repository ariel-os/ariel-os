#![cfg_attr(not(test), no_std)]

#[featurecomb::comb]
mod _featurecomb {}

pub use uuid::Uuid;

use dress_up::component::Component;
use dress_up::consts::SuitCommand;
use dress_up::{AsyncOperatingHooks, AuthState, Authenticated, New, SuitManifest};

use ariel_os_device_update::DeviceUpdater;

use ariel_os_embassy::api::net;

/// A policy used to describe the applicability of provided vendor/device/class ids.
pub enum ComponentPolicy<'a> {
    /// Applies to all components.
    All,
    /// Applies to the components at the specific index.
    Index(u32),
    /// Applies to all of the components at the specified indices.
    Set(&'a [u32]),
}

// const MAX_ID_LENGTH: usize = 16;

/// Entry point for the SUIT update procedure.
///
/// This struct receives the bytes that make up the manifest,
/// authenticates the manifest and then processes it,
/// including fetching the payload and writing it of a storage backend (only NVM at this point).
pub struct SuitProcessor<'a, STATE: AuthState, const CHUNK_SIZE: usize, U> {
    /// The SUIT manifest.
    manifest: SuitManifest<'a, STATE>,

    /// Updater responsible for writing and reading the update components.
    updater: core::cell::RefCell<U>,

    /// Size of the component described by the manifest.
    component_size: core::cell::RefCell<usize>,

    /// Components that the SUIT processor is expected to encounter.
    /// Can be empty if all of the various IDs have [`ComponentPolicy::All`].
    /// In practice we only support up to one component in the manifest.
    /// IDs are checked against the components but the read and writes aren't.
    components: &'a [&'a [u8]],

    /// Vendors IDs alongside their [`ComponentPolicy`].
    vendor_ids: &'a [(&'a Uuid, ComponentPolicy<'a>)],

    /// Class IDs alongside their [`ComponentPolicy`].
    class_ids: &'a [(&'a Uuid, ComponentPolicy<'a>)],

    /// Device IDs alongside their [`ComponentPolicy`].
    device_ids: &'a [(&'a Uuid, ComponentPolicy<'a>)],
}

impl<'a, const CHUNK_SIZE: usize, U> SuitProcessor<'a, New, CHUNK_SIZE, U> {
    /// Create a new Suit Manifest processor from a cbor-encoded SUIT manifest.
    pub fn new(
        cbor: &'a impl AsRef<[u8]>,
        updater: U,
        components: Option<&'a [&'a [u8]]>,
        vendor_ids: &'a [(&'a Uuid, ComponentPolicy<'a>)],
        class_ids: &'a [(&'a Uuid, ComponentPolicy<'a>)],
        device_ids: Option<&'a [(&'a Uuid, ComponentPolicy<'a>)]>,
    ) -> Self {
        Self {
            manifest: SuitManifest::from_bytes(cbor),
            updater: core::cell::RefCell::new(updater),
            component_size: core::cell::RefCell::new(0),
            components: components.unwrap_or_default(),
            vendor_ids,
            class_ids,
            device_ids: device_ids.unwrap_or_default(),
        }
    }

    /// Authenticate a new Suit Manifest.
    ///
    /// # Errors
    ///
    /// When the function given as an argument errors.
    ///
    pub fn authenticate<F, E>(
        self,
        authenticate: F,
    ) -> Result<SuitProcessor<'a, Authenticated, CHUNK_SIZE, U>, dress_up::error::Error>
    where
        F: Fn(&[u8], &[u8]) -> Result<bool, E>,
    {
        Ok(SuitProcessor {
            manifest: self.manifest.authenticate(|cose, payload| {
                authenticate(cose, payload)
                    .map_err(|_e| dress_up::error::Error::AuthenticationFailure)
            })?,
            updater: self.updater,
            component_size: self.component_size,
            components: self.components,
            vendor_ids: self.vendor_ids,
            class_ids: self.class_ids,
            device_ids: self.device_ids,
        })
    }
}

impl<const CHUNK_SIZE: usize, T: DeviceUpdater, U: core::ops::DerefMut<Target = T>>
    SuitProcessor<'_, Authenticated, CHUNK_SIZE, U>
{
    /// Process the manifest, including the fetching and writing into a storage backend.
    ///
    /// # Errors
    ///
    /// If any of the steps that occur when processing the manifest fail.
    ///
    pub async fn process_full_manifest(&self) -> Result<(), dress_up::error::Error> {
        let envelope = self.manifest.envelope()?;
        let manifest = envelope.manifest()?;

        let sequence_number = manifest.sequence_number()?;

        ariel_os_log::trace!("Found Manifest with sequence Number: {}", sequence_number);

        if manifest.has_payload_fetch()? {
            manifest.async_execute_payload_fetch(self).await?;
        }
        if manifest.has_payload_installation()? {
            manifest.async_execute_payload_installation(self).await?;
        }

        if manifest.has_image_validation()? {
            manifest.async_execute_image_validation(self).await?;
        }
        Ok(())
    }

    pub fn into_updater(self) -> U {
        self.updater.into_inner()
    }
}

impl<const CHUNK_SIZE: usize, T: DeviceUpdater, U: core::ops::DerefMut<Target = T>>
    AsyncOperatingHooks for SuitProcessor<'_, Authenticated, CHUNK_SIZE, U>
{
    type ReadWriteBufferSize = generic_array::typenum::U64;

    #[allow(clippy::unused_async_trait_impl)]
    async fn match_vendor_id(
        &self,
        uuid: Uuid,
        component: &dress_up::component::Component<'_>,
    ) -> Result<bool, dress_up::error::Error> {
        // Try to see if a vendor ID matches `uuid`
        if let Some(vendor_id) = self.vendor_ids.iter().find(|id| *id.0 == uuid) {
            // Then check the policy
            match vendor_id.1 {
                ComponentPolicy::All => Ok(true),
                // verify there is a component at index i and then that it matches.
                ComponentPolicy::Index(i) => {
                    let valid_comp = self
                        .components
                        .get(usize::try_from(i).unwrap())
                        .ok_or(dress_up::error::Error::InvalidSourceComponent { identifier: i })?;
                    Ok(Component::from_bytes(valid_comp) == *component)
                }
                // Same as above, iterating over the indices.
                ComponentPolicy::Set(indices) => {
                    for idx in indices {
                        let valid_comp =
                            self.components.get(usize::try_from(*idx).unwrap()).ok_or(
                                dress_up::error::Error::InvalidSourceComponent { identifier: *idx },
                            )?;
                        if Component::from_bytes(valid_comp) == *component {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
            }
        } else {
            Ok(false)
        }
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn match_device_id(
        &self,
        uuid: Uuid,
        component: &dress_up::component::Component<'_>,
    ) -> Result<bool, dress_up::error::Error> {
        // Try to see if a vendor ID matches `uuid`
        if let Some(vendor_id) = self.device_ids.iter().find(|id| *id.0 == uuid) {
            // Then check the policy
            match vendor_id.1 {
                ComponentPolicy::All => Ok(true),
                // verify there is a component at index i and then that it matches.
                ComponentPolicy::Index(i) => {
                    let valid_comp = self
                        .components
                        .get(usize::try_from(i).unwrap())
                        .ok_or(dress_up::error::Error::InvalidSourceComponent { identifier: i })?;
                    Ok(Component::from_bytes(valid_comp) == *component)
                }
                // Same as above, iterating over the indices.
                ComponentPolicy::Set(indices) => {
                    for idx in indices {
                        let valid_comp =
                            self.components.get(usize::try_from(*idx).unwrap()).ok_or(
                                dress_up::error::Error::InvalidSourceComponent { identifier: *idx },
                            )?;
                        if Component::from_bytes(valid_comp) == *component {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
            }
        } else {
            Ok(false)
        }
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn match_class_id(
        &self,
        uuid: Uuid,
        component: &dress_up::component::Component<'_>,
    ) -> Result<bool, dress_up::error::Error> {
        // Try to see if a vendor ID matches `uuid`
        if let Some(vendor_id) = self.class_ids.iter().find(|id| *id.0 == uuid) {
            // Then check the policy
            match vendor_id.1 {
                ComponentPolicy::All => Ok(true),
                // verify there is a component at index i and then that it matches.
                ComponentPolicy::Index(i) => {
                    let valid_comp = self
                        .components
                        .get(usize::try_from(i).unwrap())
                        .ok_or(dress_up::error::Error::InvalidSourceComponent { identifier: i })?;
                    Ok(Component::from_bytes(valid_comp) == *component)
                }
                // Same as above, iterating over the indices.
                ComponentPolicy::Set(indices) => {
                    for idx in indices {
                        let valid_comp =
                            self.components.get(usize::try_from(*idx).unwrap()).ok_or(
                                dress_up::error::Error::InvalidSourceComponent { identifier: *idx },
                            )?;
                        if Component::from_bytes(valid_comp) == *component {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
            }
        } else {
            Ok(false)
        }
    }

    #[allow(clippy::await_holding_refcell_ref)]
    async fn component_read(
        &self,
        _component: &dress_up::component::Component<'_>,
        _slot: Option<u64>,
        offset: usize,
        bytes: &mut [u8],
    ) -> Result<(), dress_up::error::Error> {
        self.updater
            .borrow_mut()
            .read_firmware(u32::try_from(offset).unwrap(), bytes)
            .await
            // `component_read` is only called as part of the image match process
            .map_err(|_e| dress_up::error::Error::ConditionMatchFail {
                command: SuitCommand::ImageMatch,
                position: 0,
            })
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn component_write(
        &self,
        _component: &dress_up::component::Component<'_>,
        _slot: Option<u64>,
        _offset: usize,
        _bytes: &[u8],
    ) -> Result<(), dress_up::error::Error> {
        Err(dress_up::error::Error::UnsupportedCommand {
            command: SuitCommand::WriteContent,
        })
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn component_size(
        &self,
        _component: &dress_up::component::Component<'_>,
    ) -> Result<usize, dress_up::error::Error> {
        ariel_os_log::trace!("{}", *self.component_size.borrow());
        Ok(*self.component_size.borrow())
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn component_capacity(
        &self,
        _component: &dress_up::component::Component<'_>,
    ) -> Result<usize, dress_up::error::Error> {
        // FIXME: read from the updater.
        Ok(usize::MAX)
    }

    #[allow(clippy::unused_async_trait_impl)]
    async fn match_component_slot(
        &self,
        _component: &Component<'_>,
        _component_slot: u64,
    ) -> Result<bool, dress_up::error::Error> {
        Ok(true)
    }

    #[allow(clippy::await_holding_refcell_ref)]
    async fn fetch(
        &self,
        component: &Component<'_>,
        slot: Option<u64>,
        uri: &str,
    ) -> Result<(), dress_up::error::Error> {
        ariel_os_log::trace!(
            "Fetching component {:?} to be put in slot {:?} at uri {}",
            component,
            slot,
            uri
        );

        let maximum_capacity = self
            .component_capacity(component)
            .await?
            .try_into()
            .unwrap_or(u32::MAX);

        let stack = net::network_stack().await.unwrap();

        let dns_client = embassy_net::dns::DnsSocket::new(stack);

        let mut chunk = [0u8; CHUNK_SIZE];

        #[cfg(feature = "http")]
        let tcp_state =
            embassy_net::tcp::client::TcpClientState::<1, CHUNK_SIZE, CHUNK_SIZE>::new();
        #[cfg(feature = "http")]
        let tcp_client = embassy_net::tcp::client::TcpClient::new(stack, &tcp_state);

        let mut stream = cfg_select! {
            feature = "http" => {
                ariel_os_update_transports::fetch_from_uri::<_,_, CHUNK_SIZE, CHUNK_SIZE>(
                    &tcp_client,
                    &dns_client,
                    uri,
                    &mut chunk,
                    maximum_capacity
                ).await
            },
            feature = "coap" => {
                ariel_os_update_transports::fetch_from_uri::<_, _, CHUNK_SIZE>(
                    &dns_client,
                    uri,
                    &mut chunk,
                    maximum_capacity
                ).await
            }
        }
        .map_err(|e| {
            ariel_os_log::error!("Error when initiating the transport: {:?}", e);
            dress_up::error::Error::ConditionMatchFail {
                command: SuitCommand::Fetch,
                position: 0,
            }
        })?;

        let mut offset = 0;
        while let Some(maybe_chunk) = stream.next().await {
            let chunk = maybe_chunk.map_err(|_| dress_up::error::Error::ConditionMatchFail {
                command: SuitCommand::Fetch,
                position: 0,
            })?;
            self.updater
                .borrow_mut()
                .write_firmware(offset, chunk.bytes())
                .await
                .map_err(|_| dress_up::error::Error::ConditionMatchFail {
                    command: SuitCommand::Fetch,
                    position: 0,
                })?;
            offset += u32::try_from(chunk.bytes().len()).unwrap();
        }
        self.component_size.replace(offset as usize);
        Ok(())
    }
}
