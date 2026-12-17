"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useId, useState } from "react";
import { BookUser } from "lucide-react";
import {
  AddressBookError,
  isStellarAddress,
  loadAddressBook,
  saveAddress,
  type AddressBookEntry,
} from "@/lib/addressBook";

interface AddressBookPickerProps {
  /** The connected wallet; the book shown is this wallet's own. */
  owner: string | null | undefined;
  /** The address currently typed in the field this picker serves. */
  currentAddress?: string;
  /** Called with the chosen saved address. */
  onSelect: (address: string) => void;
  disabled?: boolean;
}

function shorten(address: string) {
  return `${address.slice(0, 6)}…${address.slice(-4)}`;
}

/**
 * Lets the user fill an address field from their personal address book, and
 * save the address currently in the field under a label of their choosing.
 */
export default function AddressBookPicker({ owner, currentAddress = "", onSelect, disabled }: AddressBookPickerProps) {
  const id = useId();
  const [book, setBook] = useState<{ owner: typeof owner; entries: AddressBookEntry[] }>(() => ({
    owner,
    entries: loadAddressBook(owner),
  }));
  const [label, setLabel] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  // A different wallet connected: show that wallet's own book, never the previous one.
  if (book.owner !== owner) {
    setBook({ owner, entries: loadAddressBook(owner) });
  }
  const entries = book.owner === owner ? book.entries : [];

  if (!owner) return null;

  const canSave = !disabled && isStellarAddress(currentAddress) && label.trim().length > 0;

  function handleSave() {
    try {
      setBook({ owner, entries: saveAddress(owner, { label, address: currentAddress }) });
      setLabel("");
      setMessage("Address saved to your address book.");
    } catch (error) {
      setMessage(error instanceof AddressBookError ? error.message : "Could not save this address.");
    }
  }

  return (
    <div data-testid="address-book" className="space-y-2 rounded-lg border border-slate-800 p-3">
      <div className="flex items-center gap-2 text-xs font-semibold text-slate-300">
        <BookUser className="h-4 w-4" aria-hidden="true" />
        Address book
      </div>
      {entries.length > 0 ? (
        <>
          <label htmlFor={`${id}-select`} className="sr-only">
            Choose a saved address
          </label>
          <select
            id={`${id}-select`}
            className="input-field w-full text-xs"
            value=""
            disabled={disabled}
            onChange={(e) => {
              if (e.target.value) onSelect(e.target.value);
            }}
          >
            <option value="">Choose a saved address…</option>
            {entries.map((entry) => (
              <option key={entry.address} value={entry.address}>
                {entry.label} ({shorten(entry.address)})
              </option>
            ))}
          </select>
        </>
      ) : (
        <p className="text-xs text-slate-400">No saved addresses yet.</p>
      )}
      <div className="flex flex-col gap-2 sm:flex-row">
        <label htmlFor={`${id}-label`} className="sr-only">
          Label for the address above
        </label>
        <input
          id={`${id}-label`}
          type="text"
          maxLength={40}
          placeholder="Label, e.g. My savings wallet"
          className="input-field flex-1 text-xs"
          value={label}
          disabled={disabled}
          onChange={(e) => setLabel(e.target.value)}
        />
        <button type="button" className="btn-cta py-2 px-4 !text-xs" disabled={!canSave} onClick={handleSave}>
          Save address
        </button>
      </div>
      {message && (
        <p role="status" className="text-xs text-slate-400">
          {message}
        </p>
      )}
    </div>
  );
}
