#!/usr/bin/env node
/**
 * Minimal read-only client for the deprader_router Soroban contract on
 * Stellar testnet. Fetches a bounty and every claim submitted against it
 * and prints the result — no submitted transactions, no UI.
 *
 * Usage:
 *   npm start -- --bounty-id 1
 *   npm start -- --bounty-id 1 --contract C... --rpc https://...
 *
 * --bounty-id defaults to 1, the bounty used in the on-chain
 * create_bounty -> submit_claim -> reject_claim -> release cycle described
 * in PROGRESS.md, so running with no flags exercises real data.
 *
 * --contract / --rpc override the target deployment. When omitted, the
 * DEPRADAR_CONTRACT_ID / DEPRADAR_RPC_URL env vars are used, falling back
 * to the default testnet deployment below.
 *
 * --all fetches every bounty (using bounty_count) and its claims instead
 * of a single bounty. --json prints a single JSON document instead of the
 * human-readable output; combined with --all it includes every bounty.
 */
import { rpc } from "@stellar/stellar-sdk";

export const DEFAULT_CONTRACT_ID = "CCPRQANY467KKE4ROKCNW6TH3LY3EPVFRXIXJ5V4VCYHLJKWZPOZYQJQ";
export const DEFAULT_RPC_URL = "https://soroban-testnet.stellar.org";

const BOOLEAN_FLAGS = new Set(["all", "json", "proof", "csv", "watch"]);

export interface ParsedArgs {
  bountyId: number;
  contractId: string;
  rpcUrl: string;
  all: boolean;
  json: boolean;
  proof: boolean;
  csv: boolean;
  watch: boolean;
}

export type Env = Record<string, string | undefined>;

export function parseArgs(argv: string[], env: Env = process.env): ParsedArgs {
  const flags = new Map<string, string>();
  const booleans = new Set<string>();
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg.startsWith("--")) {
      const name = arg.slice(2);
      if (BOOLEAN_FLAGS.has(name)) {
        booleans.add(name);
      } else {
        flags.set(name, argv[i + 1]);
        i += 1;
      }
    }
  }

  const rawBountyId = flags.get("bounty-id") ?? "1";
  const bountyId = Number(rawBountyId);
  if (!Number.isInteger(bountyId) || bountyId < 0) {
    throw new Error(`--bounty-id must be a non-negative integer, got: ${rawBountyId}`);
  }

  const contractId = flags.get("contract") ?? env.DEPRADAR_CONTRACT_ID ?? DEFAULT_CONTRACT_ID;
  const rpcUrl = flags.get("rpc") ?? env.DEPRADAR_RPC_URL ?? DEFAULT_RPC_URL;

  return {
    bountyId,
    contractId,
    rpcUrl,
    all: booleans.has("all"),
    json: booleans.has("json"),
    proof: booleans.has("proof"),
    csv: booleans.has("csv"),
    watch: booleans.has("watch"),
  };
}

/** Escapes a single CSV field per RFC 4180. */
export function csvField(value: unknown): string {
  if (value === null || value === undefined) return "";
  const text = typeof value === "string" ? value : typeof value === "object" ? JSON.stringify(value, bigIntReplacer) : String(value);
  if (/[",\r\n]/.test(text)) {
    return `"${text.replace(/"/g, '""')}"`;
  }
  return text;
}

/** Serializes bounty results as CSV: a header row plus one row per bounty. */
export function formatCsv(results: BountyResult[]): string {
  const header = ["bounty_id", "title", "reward", "status", "claim_count", "proof_ref"];
  const rows = results.map((result) => {
    const bounty = (result.bounty ?? {}) as Record<string, unknown>;
    return [
      result.bounty_id,
      bounty.title,
      bounty.reward,
      bounty.status,
      bounty.claim_count,
      result.proof_ref ?? "",
    ]
      .map(csvField)
      .join(",");
  });
  return [header.join(","), ...rows].join("\n");
}

export interface RetryOptions {
  retries?: number;
  baseDelayMs?: number;
  delay?: (ms: number) => Promise<void>;
}

function isTransientError(err: unknown): boolean {
  const message = err instanceof Error ? err.message : String(err);
  return /timeout|timed out|network|ECONNRESET|ECONNREFUSED|ETIMEDOUT|EAI_AGAIN|temporar|rate limit|429|502|503|504/i.test(
    message,
  );
}

/** Retries transient RPC errors with exponential backoff. */
export async function withRetry<T>(fn: () => Promise<T>, options: RetryOptions = {}): Promise<T> {
  const retries = options.retries ?? 3;
  const baseDelayMs = options.baseDelayMs ?? 250;
  const delay = options.delay ?? ((ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)));

  let attempt = 0;
  for (;;) {
    try {
      return await fn();
    } catch (err) {
      if (attempt >= retries || !isTransientError(err)) {
        throw err;
      }
      await delay(baseDelayMs * 2 ** attempt);
      attempt += 1;
    }
  }
}

export function bigIntReplacer(_key: string, value: unknown) {
  return typeof value === "bigint" ? value.toString() : value;
}

export interface FormatterInput {
  bountyId: number;
  contractId: string;
  rpcUrl: string;
  health: { status: string; latestLedger: number };
  bountyCount: unknown;
  bounty: unknown;
  claims: unknown[];
}

/** Renders the full read-client report as a list of output lines. */
export function formatOutput(input: FormatterInput): string[] {
  const { bountyId, contractId, rpcUrl, health, bountyCount, bounty, claims } = input;
  const lines: string[] = [];

  lines.push(`Connected to ${rpcUrl} (status: ${health.status}, latest ledger: ${health.latestLedger})`);
  lines.push(`Contract: ${contractId}`);
  lines.push(`Bounties created: ${bountyCount}\n`);

  lines.push(`get_bounty(${bountyId}) =>`);
  if (bounty === null) {
    lines.push("  (no bounty with this ID)");
    return lines;
  }
  lines.push(JSON.stringify(bounty, bigIntReplacer, 2));

  claims.forEach((claim, claimId) => {
    lines.push(`\nget_claim(${bountyId}, ${claimId}) =>`);
    lines.push(claim === null ? "  (no claim with this ID)" : JSON.stringify(claim, bigIntReplacer, 2));
  });

  return lines;
}

export interface BountyResult {
  bounty_id: number;
  bounty: unknown;
  claims: unknown[];
  proof_ref?: string | null;
}

export interface RpcClient {
  getHealth(): Promise<{ status: string; latestLedger: number }>;
  queryContract(contractId: string, method: string, args: Record<string, unknown>): Promise<{ result: unknown }>;
}

async function fetchBounty(
  server: RpcClient,
  contractId: string,
  bountyId: number,
  proof: boolean,
  retry: RetryOptions = {},
): Promise<BountyResult> {
  const { result: bounty } = await withRetry(
    () => server.queryContract(contractId, "get_bounty", { bounty_id: bountyId }),
    retry,
  );
  const claims: unknown[] = [];
  if (bounty !== null) {
    const claimCount = Number((bounty as { claim_count: number }).claim_count);
    for (let claimId = 0; claimId < claimCount; claimId += 1) {
      const { result: claim } = await withRetry(
        () =>
          server.queryContract(contractId, "get_claim", {
            bounty_id: bountyId,
            claim_id: claimId,
          }),
        retry,
      );
      claims.push(claim);
    }
  }
  const result: BountyResult = { bounty_id: bountyId, bounty, claims };
  if (proof && bounty !== null) {
    const response = await withRetry(
      () => server.queryContract(contractId, "bounty_proof", { bounty_id: bountyId }),
      retry,
    );
    result.proof_ref = proofHex(response.result);
  }
  return result;
}

export interface WatchOptions {
  server: RpcClient;
  contractId: string;
  proof: boolean;
  intervalMs?: number;
  maxPolls?: number;
  sleep?: (ms: number) => Promise<void>;
  onNewBounty?: (result: BountyResult) => void;
  retry?: RetryOptions;
}

/** Polls bounty_count and prints newly created bounties as they appear. */
export async function watchBounties(options: WatchOptions): Promise<number> {
  const { server, contractId, proof, intervalMs = 5000, maxPolls, sleep, onNewBounty, retry } = options;
  const wait = sleep ?? ((ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)));
  const emit = onNewBounty ?? ((result: BountyResult) => printBounty(result));

  const initial = await withRetry(() => server.queryContract(contractId, "bounty_count", {}), retry);
  let knownCount = Number(initial.result);

  let polls = 0;
  for (;;) {
    if (maxPolls !== undefined && polls >= maxPolls) return knownCount;
    await wait(intervalMs);
    polls += 1;

    const { result } = await withRetry(() => server.queryContract(contractId, "bounty_count", {}), retry);
    const currentCount = Number(result);
    if (currentCount > knownCount) {
      for (let id = knownCount + 1; id <= currentCount; id += 1) {
        const bounty = await fetchBounty(server, contractId, id, proof, retry);
        emit(bounty);
      }
      knownCount = currentCount;
    }
  }
}

export function proofHex(value: unknown): string | null {
  if (value === null || value === undefined) return null;
  if (!(value instanceof Uint8Array) || value.length !== 32) {
    throw new Error("Invalid bounty proof digest");
  }
  return Buffer.from(value).toString("hex");
}

function printBounty(result: BountyResult) {
  const { bounty_id: bountyId, bounty: rawBounty, claims: rawClaims } = result;
  console.log(`get_bounty(${bountyId}) =>`);
  if (rawBounty === null) {
    console.log("  (no bounty with this ID)");
    return;
  }
  console.log(JSON.stringify(rawBounty, bigIntReplacer, 2));
  if (result.proof_ref !== undefined) {
    console.log(`bounty_proof(${bountyId}) => ${result.proof_ref ?? "(no proof)"}`);
  }

  rawClaims.forEach((rawClaim, claimId) => {
    console.log(`\nget_claim(${bountyId}, ${claimId}) =>`);
    if (rawClaim === null) {
      console.log("  (no claim with this ID)");
      return;
    }
    console.log(JSON.stringify(rawClaim, bigIntReplacer, 2));
  });
}

async function main() {
  const { bountyId, contractId, rpcUrl, all, json, proof, csv, watch } = parseArgs(process.argv.slice(2));
  const server = new rpc.Server(rpcUrl);

  if (watch) {
    await watchBounties({ server, contractId, proof });
    return;
  }

  const health = await withRetry(() => server.getHealth());
  const { result: count } = await withRetry(() => server.queryContract(contractId, "bounty_count", {}));

  if (!json && !csv) {
    console.log(`Connected to ${rpcUrl} (status: ${health.status}, latest ledger: ${health.latestLedger})`);
    console.log(`Contract: ${contractId}`);
    console.log(`Bounties created: ${count}\n`);
  }

  const bountyIds = all
    ? Array.from({ length: Number(count) }, (_unused, index) => index + 1)
    : [bountyId];

  const results: BountyResult[] = [];
  for (const id of bountyIds) {
    results.push(await fetchBounty(server, contractId, id, proof));
  }

  if (csv) {
    console.log(formatCsv(results));
    return;
  }

  if (json) {
    const document = all
      ? { contract_id: contractId, bounty_count: count, bounties: results }
      : { contract_id: contractId, bounty_count: count, bounty: results[0] };
    console.log(JSON.stringify(document, bigIntReplacer, 2));
    return;
  }

  for (const result of results) {
    printBounty(result);
  }
}

if (require.main === module) {
  main().catch((err) => {
    console.error("Read failed:", err instanceof Error ? err.message : err);
    process.exitCode = 1;
  });
}
