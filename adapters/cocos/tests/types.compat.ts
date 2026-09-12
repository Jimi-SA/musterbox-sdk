// types.compat.ts — compile-time drift guard between the adapter's inlined
// types (src/types.ts, mirrored from the SDK) and the canonical declarations
// (@musterbox/sdk-ts). If the SDK's public types ever change, the assignments
// below fail to compile and this file must be updated in lockstep — preventing
// silent drift in the self-contained Cocos copy.
//
// This file is typechecked but never executed.

import type * as Adapter from '../src/types.js';
import type * as Sdk from '@musterbox/sdk-ts';

// --- Adapter config is assignable to the SDK config and vice-versa ---------
const adapterConfigToSdk: Sdk.MusterBoxConfig = null as unknown as Adapter.MusterBoxConfig;
const sdkConfigToAdapter: Adapter.MusterBoxConfig = null as unknown as Sdk.MusterBoxConfig;
void adapterConfigToSdk;
void sdkConfigToAdapter;

const adapterEventToSdk: Sdk.SdkEvent = null as unknown as Adapter.SdkEvent;
const sdkEventToAdapter: Adapter.SdkEvent = null as unknown as Sdk.SdkEvent;
void adapterEventToSdk;
void sdkEventToAdapter;

const adapterStatusToSdk: Sdk.RuntimeStatus = null as unknown as Adapter.RuntimeStatus;
const sdkStatusToAdapter: Adapter.RuntimeStatus = null as unknown as Sdk.RuntimeStatus;
void adapterStatusToSdk;
void sdkStatusToAdapter;

const adapterSessionToSdk: Sdk.SessionInfo = null as unknown as Adapter.SessionInfo;
const sdkSessionToAdapter: Adapter.SessionInfo = null as unknown as Sdk.SessionInfo;
void adapterSessionToSdk;
void sdkSessionToAdapter;

const adapterDiagToSdk: Sdk.Diagnostics = null as unknown as Adapter.Diagnostics;
const sdkDiagToAdapter: Adapter.Diagnostics = null as unknown as Sdk.Diagnostics;
void adapterDiagToSdk;
void sdkDiagToAdapter;

const adapterSubmitToSdk: Sdk.SubmitResult = null as unknown as Adapter.SubmitResult;
const sdkSubmitToAdapter: Adapter.SubmitResult = null as unknown as Sdk.SubmitResult;
void adapterSubmitToSdk;
void sdkSubmitToAdapter;

const adapterTickToSdk: Sdk.TickResult = null as unknown as Adapter.TickResult;
const sdkTickToAdapter: Adapter.TickResult = null as unknown as Sdk.TickResult;
void adapterTickToSdk;
void sdkTickToAdapter;

// --- Enumerations stay in lockstep ------------------------------------------
const adapterEnvToSdk: Sdk.Environment = null as unknown as Adapter.Environment;
const adapterStateToSdk: Sdk.RuntimeState = null as unknown as Adapter.RuntimeState;
const adapterHealthToSdk: Sdk.HealthStatus = null as unknown as Adapter.HealthStatus;
const adapterCredToSdk: Sdk.CredentialStoreKind = null as unknown as Adapter.CredentialStoreKind;
const sdkEnvToAdapter: Adapter.Environment = null as unknown as Sdk.Environment;
void adapterEnvToSdk;
void adapterStateToSdk;
void adapterHealthToSdk;
void adapterCredToSdk;
void sdkEnvToAdapter;

export type AdapterTypesInSync = typeof adapterConfigToSdk;
