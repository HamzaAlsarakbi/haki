export const EXPECTED_API_VERSION = 1;
export const EXPECTED_CONTRACT_VERSION = '0.1.0';

export type TokenScope = 'chunks:work' | 'jobs:read' | 'admin';

export interface MetaResponse {
  api_version: number;
  contract_version: string;
  work: {
    enabled: boolean;
    paused: boolean;
  };
  audio: {
    format: string;
    bitrate_kbps: number;
    sample_rate_hz: number;
  };
  recommended_concurrency: number;
  scopes: TokenScope[];
}

export class ContractError extends Error {
  readonly code: string;
  constructor(code: string, message?: string) {
    super(message ?? code);
    this.name = 'ContractError';
    this.code = code;
  }
}

export function parseSemver(v: string): [number, number, number] {
  const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(v.trim());
  if (!m) throw new ContractError('invalid_contract_version', `Invalid semver: ${v}`);
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

export function assertContractCompatible(meta: MetaResponse): void {
  if (meta.api_version !== EXPECTED_API_VERSION) {
    throw new ContractError('server_api_major', `Expected API ${EXPECTED_API_VERSION}, got ${meta.api_version}`);
  }
  const [eMaj, eMin, ePat] = parseSemver(EXPECTED_CONTRACT_VERSION);
  const [sMaj, sMin, sPat] = parseSemver(meta.contract_version);
  if (sMaj !== eMaj) {
    throw new ContractError('server_contract_major', `Contract major mismatch: ${meta.contract_version}`);
  }
  if (sMin < eMin || (sMin === eMin && sPat < ePat)) {
    throw new ContractError('server_contract_older', `Server contract ${meta.contract_version} < ${EXPECTED_CONTRACT_VERSION}`);
  }
}
