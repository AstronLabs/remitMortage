import { AddressBookError, loadAddressBook, removeAddress, saveAddress } from "../addressBook";

const ALICE = "GALICE" + "A".repeat(50);
const BOB = "GBOB" + "B".repeat(52);
const SAVINGS = "GSAVE" + "C".repeat(51);
const PARTNER = "GPART" + "D".repeat(51);

beforeEach(() => window.localStorage.clear());

describe("address book", () => {
  it("saves an address with a label and reads it back", () => {
    saveAddress(ALICE, { label: "My savings", address: SAVINGS });
    expect(loadAddressBook(ALICE)).toEqual([{ label: "My savings", address: SAVINGS }]);
  });

  it("relabels an address that is already saved instead of duplicating it", () => {
    saveAddress(ALICE, { label: "Old", address: SAVINGS });
    saveAddress(ALICE, { label: "Savings", address: SAVINGS.toLowerCase() });
    expect(loadAddressBook(ALICE)).toEqual([{ label: "Savings", address: SAVINGS }]);
  });

  it("never shows one user's book to another user", () => {
    saveAddress(ALICE, { label: "Savings", address: SAVINGS });
    saveAddress(BOB, { label: "Partner", address: PARTNER });
    expect(loadAddressBook(ALICE).map((e) => e.label)).toEqual(["Savings"]);
    expect(loadAddressBook(BOB).map((e) => e.label)).toEqual(["Partner"]);
    expect(loadAddressBook(null)).toEqual([]);
  });

  it("rejects invalid input and a missing owner", () => {
    expect(() => saveAddress(ALICE, { label: "", address: SAVINGS })).toThrow(AddressBookError);
    expect(() => saveAddress(ALICE, { label: "x", address: "not-an-address" })).toThrow(AddressBookError);
    expect(() => saveAddress(undefined, { label: "x", address: SAVINGS })).toThrow(AddressBookError);
  });

  it("removes an entry and ignores corrupted storage", () => {
    saveAddress(ALICE, { label: "Savings", address: SAVINGS });
    expect(removeAddress(ALICE, SAVINGS)).toEqual([]);
    window.localStorage.setItem(`remitmortgage:address-book:${ALICE}`, "{not json");
    expect(loadAddressBook(ALICE)).toEqual([]);
  });
});
