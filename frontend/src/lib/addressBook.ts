// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Personal wallet address book. Entries are stored in this browser only,
 * under a key derived from the owner's own wallet address, so one user's
 * book is never read back for another wallet and is never sent anywhere.
 */

export interface AddressBookEntry {
  label: string;
  address: string;
}

const KEY_PREFIX = "remitmortgage:address-book:";
const STELLAR_ADDRESS = /^G[A-Z2-7]{55}$/;
const MAX_ENTRIES = 50;
const MAX_LABEL = 40;

export class AddressBookError extends Error {}

function storage(): Storage | null {
  try {
    return typeof window === "undefined" ? null : window.localStorage;
  } catch {
    return null;
  }
}

function keyFor(owner: string): string {
  return `${KEY_PREFIX}${owner.trim().toUpperCase()}`;
}

export function isStellarAddress(value: string): boolean {
  return STELLAR_ADDRESS.test(value.trim().toUpperCase());
}

function isEntry(value: unknown): value is AddressBookEntry {
  return (
    !!value &&
    typeof (value as AddressBookEntry).label === "string" &&
    typeof (value as AddressBookEntry).address === "string" &&
    isStellarAddress((value as AddressBookEntry).address)
  );
}

/** The saved entries for `owner`; empty when no wallet is connected. */
export function loadAddressBook(owner: string | null | undefined): AddressBookEntry[] {
  const store = storage();
  if (!owner || !store) return [];
  try {
    const parsed: unknown = JSON.parse(store.getItem(keyFor(owner)) ?? "[]");
    return Array.isArray(parsed) ? parsed.filter(isEntry) : [];
  } catch {
    return [];
  }
}

function write(owner: string, entries: AddressBookEntry[]) {
  storage()?.setItem(keyFor(owner), JSON.stringify(entries));
}

/**
 * Saves `address` under `label` in `owner`'s book. Saving an address that is
 * already in the book replaces its label. Returns the updated book.
 */
export function saveAddress(owner: string | null | undefined, entry: AddressBookEntry): AddressBookEntry[] {
  if (!owner) throw new AddressBookError("Connect a wallet to use your address book.");
  const label = entry.label.trim();
  const address = entry.address.trim().toUpperCase();
  if (!label) throw new AddressBookError("Enter a label for this address.");
  if (label.length > MAX_LABEL) throw new AddressBookError(`Labels can be at most ${MAX_LABEL} characters.`);
  if (!isStellarAddress(address)) throw new AddressBookError("Enter a valid Stellar address (G…).");

  const others = loadAddressBook(owner).filter((e) => e.address !== address);
  if (others.length >= MAX_ENTRIES) {
    throw new AddressBookError(`Your address book can hold at most ${MAX_ENTRIES} addresses.`);
  }
  const next = [...others, { label, address }].sort((a, b) => a.label.localeCompare(b.label));
  write(owner, next);
  return next;
}

export function removeAddress(owner: string | null | undefined, address: string): AddressBookEntry[] {
  if (!owner) return [];
  const next = loadAddressBook(owner).filter((e) => e.address !== address.trim().toUpperCase());
  write(owner, next);
  return next;
}
