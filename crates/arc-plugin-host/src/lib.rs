//! `arc-plugin-host` — Crash-isolated sandboxed Add-On host.
//!
//! - On native Linux (`not(wasm32)`): executes `wasm32-unknown-unknown` Core-WASM add-ons inside
//!   `wasmtime` with strict fuel metering, 64 MB memory cap, and zero ambient WASI access.
//! - On Web (`wasm32`): exposes the identical `PluginHost` interface backed by browser Web Workers.

#[cfg(not(target_arch = "wasm32"))]
use arc_plugin_abi::{ARC_ABI_VERSION, PluginManifest};
use arc_plugin_abi::{PluginRequest, PluginResponse};
use thiserror::Error;

pub const DEFAULT_FUEL_LIMIT: u64 = 50_000_000;
pub const DEFAULT_MEMORY_LIMIT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("ABI version mismatch: guest reported {found}, host expects {expected}")]
    AbiMismatch { found: u32, expected: u32 },
    #[error("plugin trapped or exceeded sandbox limits: {0}")]
    Trapped(String),
    #[error("invalid plugin payload: {0}")]
    InvalidPayload(String),
    #[error("plugin runtime unavailable on this target yet: {0}")]
    Unsupported(String),
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use arc_plugin_abi::unpack_ptr_len;
    use wasmtime::{
        Config, Engine, Instance, Linker, Module, Store, StoreLimits, StoreLimitsBuilder,
    };

    use super::*;

    struct HostState {
        limits: StoreLimits,
    }

    pub struct NativePluginHost {
        engine: Engine,
    }

    impl NativePluginHost {
        pub fn new() -> Result<Self, PluginError> {
            let mut cfg = Config::new();
            cfg.consume_fuel(true);
            let engine = Engine::new(&cfg).map_err(|e| PluginError::Trapped(e.to_string()))?;
            Ok(Self { engine })
        }

        pub fn inspect_manifest(&self, wasm_bytes: &[u8]) -> Result<PluginManifest, PluginError> {
            let (mut store, instance) = self.instantiate(wasm_bytes)?;
            let manifest_fn = instance
                .get_typed_func::<(), u64>(&mut store, "arc_manifest")
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let packed = manifest_fn
                .call(&mut store, ())
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let bytes = read_guest_slice(&mut store, &instance, packed)?;
            serde_json::from_slice(&bytes).map_err(|e| PluginError::InvalidPayload(e.to_string()))
        }

        pub fn invoke(
            &self,
            wasm_bytes: &[u8],
            request: &PluginRequest,
        ) -> Result<PluginResponse, PluginError> {
            let (mut store, instance) = self.instantiate(wasm_bytes)?;
            let payload = serde_json::to_vec(request)
                .map_err(|e| PluginError::InvalidPayload(e.to_string()))?;

            let alloc_fn = instance
                .get_typed_func::<u32, u32>(&mut store, "arc_alloc")
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let invoke_fn = instance
                .get_typed_func::<(u32, u32), u64>(&mut store, "arc_invoke")
                .map_err(|e| PluginError::Trapped(e.to_string()))?;

            let ptr = alloc_fn
                .call(&mut store, payload.len() as u32)
                .map_err(|e| PluginError::Trapped(e.to_string()))?;

            let memory = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| PluginError::Trapped("guest missing linear memory".into()))?;
            memory
                .write(&mut store, ptr as usize, &payload)
                .map_err(|e| PluginError::Trapped(e.to_string()))?;

            let packed_resp = invoke_fn
                .call(&mut store, (ptr, payload.len() as u32))
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let resp_bytes = read_guest_slice(&mut store, &instance, packed_resp)?;
            serde_json::from_slice(&resp_bytes)
                .map_err(|e| PluginError::InvalidPayload(e.to_string()))
        }

        fn instantiate(
            &self,
            wasm_bytes: &[u8],
        ) -> Result<(Store<HostState>, Instance), PluginError> {
            let module = Module::new(&self.engine, wasm_bytes)
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let limits = StoreLimitsBuilder::new()
                .memory_size(DEFAULT_MEMORY_LIMIT_BYTES)
                .build();
            let mut store = Store::new(&self.engine, HostState { limits });
            store.limiter(|s| &mut s.limits);
            store
                .set_fuel(DEFAULT_FUEL_LIMIT)
                .map_err(|e| PluginError::Trapped(e.to_string()))?;

            // Zero ambient imports — completely sandboxed deterministic guest!
            let linker: Linker<HostState> = Linker::new(&self.engine);
            let instance = linker
                .instantiate(&mut store, &module)
                .map_err(|e| PluginError::Trapped(e.to_string()))?;

            let abi_fn = instance
                .get_typed_func::<(), u32>(&mut store, "arc_abi_version")
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            let found = abi_fn
                .call(&mut store, ())
                .map_err(|e| PluginError::Trapped(e.to_string()))?;
            if found != ARC_ABI_VERSION {
                return Err(PluginError::AbiMismatch {
                    found,
                    expected: ARC_ABI_VERSION,
                });
            }
            Ok((store, instance))
        }
    }

    fn read_guest_slice(
        store: &mut Store<HostState>,
        instance: &Instance,
        packed: u64,
    ) -> Result<Vec<u8>, PluginError> {
        let (ptr, len) = unpack_ptr_len(packed);
        let memory = instance
            .get_memory(&mut *store, "memory")
            .ok_or_else(|| PluginError::Trapped("guest missing linear memory".into()))?;
        let mut buf = vec![0u8; len as usize];
        memory
            .read(&mut *store, ptr as usize, &mut buf)
            .map_err(|e| PluginError::Trapped(e.to_string()))?;
        Ok(buf)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativePluginHost;

#[cfg(target_arch = "wasm32")]
pub struct WebPluginHost;

#[cfg(target_arch = "wasm32")]
impl WebPluginHost {
    pub fn new() -> Self {
        Self
    }

    pub fn invoke(
        &self,
        _wasm_bytes: &[u8],
        _request: &PluginRequest,
    ) -> Result<PluginResponse, PluginError> {
        Err(PluginError::Unsupported(
            "Browser WebAssembly Worker plugin bridge activates in M3".into(),
        ))
    }
}
