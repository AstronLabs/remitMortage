// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import {
  Address,
  BASE_FEE,
  Contract,
  Networks,
  TransactionBuilder,
  nativeToScVal,
  rpc as SorobanRpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import { getRpcServer } from "./soroban-rpc";
import { signAndSubmit } from "./soroban-client";
import { fetchTransactionStatus } from "./soroban-rpc";
import type { CollateralState } from "./collateralTopUp";

/** Everything the top-up flow needs from the chain; injected so the UI is testable. */
export interface CollateralChain {
  /** Reads the loan's current on-chain collateral state. */
  readLoan(loanId: string, account: string): Promise<LoanCollateralView>;
  /** Builds, previews, signs and submits `top_up_collateral`; resolves with the tx hash. */
  submitTopUp(loanId: string, account: string, amountStroops: bigint): Promise<string>;
  /** Resolves once the transaction has finalised on-chain, or rejects if it failed. */
  waitForConfirmation(hash: string): Promise<void>;
}

export interface LoanCollateralView {
  state: CollateralState;
  /** The ratio the contract itself reports (`get_releasable_collateral`). */
  onChainRatioBps: number;
  /** True only for an `Approved` loan — the only status that accepts a top-up. */
  topUpAllowed: boolean;
  status: string;
}

function poolContractId(): string {
  const id = process.env.NEXT_PUBLIC_LENDING_POOL_CONTRACT_ID;
  if (!id) throw new Error("The lending pool contract is not configured.");
  return id;
}

function networkPassphrase(): string {
  return process.env.NEXT_PUBLIC_NETWORK_PASSPHRASE || Networks.TESTNET;
}

function loanIdScVal(loanId: string) {
  return nativeToScVal(Buffer.from(loanId.trim(), "hex"), { type: "bytes" });
}

async function simulateRead(account: string, method: string, ...args: xdr.ScVal[]): Promise<unknown> {
  const server = getRpcServer();
  const source = await server.getAccount(account);
  const tx = new TransactionBuilder(source, { fee: BASE_FEE, networkPassphrase: networkPassphrase() })
    .addOperation(new Contract(poolContractId()).call(method, ...args))
    .setTimeout(60)
    .build();
  const simulated = await server.simulateTransaction(tx);
  if (SorobanRpc.Api.isSimulationError(simulated)) {
    throw new Error(`Could not read ${method}: ${simulated.error}`);
  }
  const retval = (simulated as SorobanRpc.Api.SimulateTransactionSuccessResponse).result?.retval;
  if (!retval) throw new Error(`Could not read ${method}.`);
  return scValToNative(retval);
}

function statusName(value: unknown): string {
  if (Array.isArray(value)) return String(value[0]);
  if (typeof value === "string") return value;
  return String(value);
}

const DEFAULT_COLLATERAL_NUMERATOR = 30n;
const DEFAULT_COLLATERAL_DENOMINATOR = 70n;

export const sorobanCollateralChain: CollateralChain = {
  async readLoan(loanId, account) {
    const id = loanIdScVal(loanId);
    const loan = (await simulateRead(account, "get_loan_info", id)) as {
      principal: bigint;
      repaid: bigint;
      status: unknown;
    };
    const collateral = (await simulateRead(account, "get_loan_collateral", id)) as {
      initial_collateral: bigint;
      released_collateral: bigint;
      asset_class: string;
    } | null;

    // No record yet: the contract derives the default 70/30 record on demand.
    const initialCollateral = collateral
      ? BigInt(collateral.initial_collateral)
      : (BigInt(loan.principal) * DEFAULT_COLLATERAL_NUMERATOR) / DEFAULT_COLLATERAL_DENOMINATOR;
    const releasedCollateral = collateral ? BigInt(collateral.released_collateral) : 0n;
    const assetClass = collateral ? collateral.asset_class : "unclassified";

    const haircut = await simulateRead(
      account,
      "get_asset_class_haircut",
      nativeToScVal(assetClass, { type: "symbol" })
    );
    const releasable = (await simulateRead(account, "get_releasable_collateral", id)) as unknown[];
    const status = statusName(loan.status);

    return {
      state: {
        principal: BigInt(loan.principal),
        repaid: BigInt(loan.repaid),
        initialCollateral,
        releasedCollateral,
        haircutBps: Number(haircut),
      },
      onChainRatioBps: Number(releasable[2]),
      topUpAllowed: status === "Approved",
      status,
    };
  },

  async submitTopUp(loanId, account, amountStroops) {
    const server = getRpcServer();
    const source = await server.getAccount(account);
    const tx = new TransactionBuilder(source, { fee: BASE_FEE, networkPassphrase: networkPassphrase() })
      .addOperation(
        new Contract(poolContractId()).call(
          "top_up_collateral",
          loanIdScVal(loanId),
          Address.fromString(account).toScVal(),
          nativeToScVal(amountStroops, { type: "i128" })
        )
      )
      .setTimeout(300)
      .build();

    const simulated = await server.simulateTransaction(tx);
    if (SorobanRpc.Api.isSimulationError(simulated)) {
      throw new Error(`Simulation failed: ${simulated.error}`);
    }
    const xdr = SorobanRpc.assembleTransaction(tx, simulated).build().toXDR();
    // signAndSubmit simulates and previews before the wallet is ever opened.
    return signAndSubmit(xdr, { intent: { account } });
  },

  async waitForConfirmation(hash) {
    for (let attempt = 0; attempt < 30; attempt += 1) {
      const response = await fetchTransactionStatus(hash);
      if (response.status === SorobanRpc.Api.GetTransactionStatus.SUCCESS) return;
      if (response.status === SorobanRpc.Api.GetTransactionStatus.FAILED) {
        throw new Error("The top-up was rejected on-chain.");
      }
      await new Promise((resolve) => setTimeout(resolve, 2000));
    }
    throw new Error("The top-up has not confirmed yet. Check the transaction again shortly.");
  },
};
