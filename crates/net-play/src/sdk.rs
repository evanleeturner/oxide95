// SPDX-License-Identifier: MIT
//! `dplay.h`'s answers, the SDK's names kept. The names and what each means
//! are Microsoft's DirectX reference for the two creators; the generic COM
//! numbers are Microsoft's COM error codes page; `DPERR_UNAVAILABLE`'s
//! number, which no Microsoft page read here gives, is the header's
//! `MAKE_DPHRESULT(250)` under `DirectPlay`'s facility, `0x877`.

/// `DP_OK`, COM's `S_OK`.
pub const DP_OK: u32 = 0;
/// `DPERR_UNAVAILABLE`, `MAKE_DPHRESULT(250)`: no `DirectPlay` object could
/// be made.
pub const DPERR_UNAVAILABLE: u32 = 0x8877_00fa;
/// `DPERR_INVALIDPARAMS`, COM's `E_INVALIDARG`.
pub const DPERR_INVALIDPARAMS: u32 = 0x8007_0057;
/// `DPERR_OUTOFMEMORY`, COM's `E_OUTOFMEMORY`.
pub const DPERR_OUTOFMEMORY: u32 = 0x8007_000e;
/// `CLASS_E_NOAGGREGATION`: the object takes no outer `IUnknown`.
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
