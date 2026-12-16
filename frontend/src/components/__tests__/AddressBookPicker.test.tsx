import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import AddressBookPicker from "../AddressBookPicker";
import { saveAddress } from "@/lib/addressBook";

const ALICE = "GALICE" + "A".repeat(50);
const BOB = "GBOB" + "B".repeat(52);
const SAVINGS = "GSAVE" + "C".repeat(51);

beforeEach(() => window.localStorage.clear());

it("saves the current address under a label and offers it for selection", async () => {
  const user = userEvent.setup();
  const onSelect = jest.fn();
  render(<AddressBookPicker owner={ALICE} currentAddress={SAVINGS} onSelect={onSelect} />);

  await user.type(screen.getByLabelText("Label for the address above"), "My savings");
  await user.click(screen.getByRole("button", { name: "Save address" }));
  expect(screen.getByRole("status")).toHaveTextContent("Address saved");

  const select = screen.getByLabelText("Choose a saved address");
  expect(screen.getByRole("option", { name: /My savings/ })).toBeInTheDocument();
  await user.selectOptions(select, SAVINGS);
  expect(onSelect).toHaveBeenCalledWith(SAVINGS);
});

it("shows only the connected wallet's own entries", () => {
  saveAddress(ALICE, { label: "Alice savings", address: SAVINGS });
  const { rerender } = render(<AddressBookPicker owner={ALICE} onSelect={jest.fn()} />);
  expect(screen.getByRole("option", { name: /Alice savings/ })).toBeInTheDocument();

  rerender(<AddressBookPicker owner={BOB} onSelect={jest.fn()} />);
  expect(screen.queryByRole("option", { name: /Alice savings/ })).not.toBeInTheDocument();
  expect(screen.getByText("No saved addresses yet.")).toBeInTheDocument();
});

it("renders nothing without a connected wallet", () => {
  const { container } = render(<AddressBookPicker owner={null} onSelect={jest.fn()} />);
  expect(container).toBeEmptyDOMElement();
});
