import { describe, expect, it, vi } from "vitest";
import {
  formatBountyCsv,
  parseArgs,
  proofHex,
  retryRpc,
  watchBounties,
} from "./index";

describe("bounty report proofs", () => {
  it("looks up the proof only when requested", () => {
    expect(parseArgs([], {}).proof).toBe(false);
    expect(parseArgs(["--proof", "--bounty-id", "2"], {}).proof).toBe(true);
  });

  it("formats a 32-byte digest and rejects malformed values", () => {
    expect(proofHex(Uint8Array.from({ length: 32 }, () => 42))).toBe("2a".repeat(32));
    expect(proofHex(null)).toBeNull();
    expect(() => proofHex(new Uint8Array(31))).toThrow("Invalid bounty proof digest");
  });
});

describe("CSV export", () => {
  it("writes one row per bounty and escapes commas, quotes and newlines", () => {
    const bounties = [
      {
        id: 1,
        title: "Fix, the bug",
        description: 'He said "hello"\nand left',
        reward: 100,
        status: "open",
      },
      {
        id: 2,
        title: "Plain title",
        description: "No special characters",
        reward: 250,
        status: "closed",
      },
    ];

    const csv = formatBountyCsv(bounties);
    const lines = csv.trimEnd().split("\n");

    expect(lines[0]).toBe("id,title,description,reward,status");
    expect(lines[1]).toBe('1,"Fix, the bug","He said ""hello""\nand left",100,open');
    expect(lines[2]).toBe("2,Plain title,No special characters,250,closed");
    expect(lines).toHaveLength(3);
  });

  it("emits only a header when there are no bounties", () => {
    expect(formatBountyCsv([])).toBe("id,title,description,reward,status\n");
  });
});

describe("watch mode", () => {
  it("prints only newly appearing bounties as bounty_count grows", async () => {
    const bounties = [
      { id: 1, title: "First", description: "one", reward: 10, status: "open" },
      { id: 2, title: "Second", description: "two", reward: 20, status: "open" },
      { id: 3, title: "Third", description: "three", reward: 30, status: "open" },
    ];

    let count = 1;
    const rpc = {
      bountyCount: vi.fn(async () => count),
      listBounties: vi.fn(async (from: number, to: number) =>
        bounties.slice(from, to),
      ),
    };

    const printed: number[] = [];
    const onBounty = (bounty: { id: number }) => {
      printed.push(bounty.id);
    };

    const sleep = vi.fn(async () => {
      count = Math.min(count + 1, 3);
    });

    await watchBounties({
      rpc,
      intervalMs: 0,
      sleep,
      onBounty,
      maxPolls: 3,
    });

    expect(rpc.bountyCount).toHaveBeenCalledTimes(3);
    expect(printed).toEqual([1, 2, 3]);
  });

  it("does not reprint existing bounties when the count is unchanged", async () => {
    const bounties = [
      { id: 1, title: "First", description: "one", reward: 10, status: "open" },
      { id: 2, title: "Second", description: "two", reward: 20, status: "open" },
    ];

    let count = 1;
    const rpc = {
      bountyCount: vi.fn(async () => count),
      listBounties: vi.fn(async (from: number, to: number) =>
        bounties.slice(from, to),
      ),
    };

    const printed: number[] = [];
    const sleep = vi.fn(async () => {
      // Second poll sees the same count, third poll sees a new bounty.
      if (rpc.bountyCount.mock.calls.length >= 2) {
        count = 2;
      }
    });

    await watchBounties({
      rpc,
      intervalMs: 0,
      sleep,
      onBounty: (bounty: { id: number }) => printed.push(bounty.id),
      maxPolls: 3,
    });

    expect(printed).toEqual([1, 2]);
  });
});

describe("retryRpc", () => {
  it("retries transient failures and succeeds on the third attempt", async () => {
    const fn = vi
      .fn()
      .mockRejectedValueOnce(new Error("transient 1"))
      .mockRejectedValueOnce(new Error("transient 2"))
      .mockResolvedValueOnce("ok");

    const sleep = vi.fn(async () => {});

    const result = await retryRpc(fn, { retries: 3, sleep });

    expect(result).toBe("ok");
    expect(fn).toHaveBeenCalledTimes(3);
    expect(sleep).toHaveBeenCalledTimes(2);
  });

  it("gives up after exhausting retries", async () => {
    const fn = vi.fn().mockRejectedValue(new Error("permanent"));
    const sleep = vi.fn(async () => {});

    await expect(retryRpc(fn, { retries: 3, sleep })).rejects.toThrow("permanent");
    expect(fn).toHaveBeenCalledTimes(3);
  });
});