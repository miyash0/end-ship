import { fireEvent, render, screen } from "@testing-library/react";
import { IconButton, Modal, Seg, Toggle } from "./index";

test("IconButton has a label and a title", () => {
  const onClick = vi.fn();
  render(<IconButton icon="plus" label="追加" onClick={onClick} />);
  const b = screen.getByRole("button", { name: "追加" });
  expect(b).toHaveAttribute("title", "追加");
  fireEvent.click(b);
  expect(onClick).toHaveBeenCalledOnce();
});

test("Modal closes on Escape and with the close button", () => {
  const onClose = vi.fn();
  render(
    <Modal title="構成の変更" onClose={onClose} closeLabel="閉じる">
      <p>本文</p>
    </Modal>,
  );
  expect(screen.getByRole("dialog", { name: "構成の変更" })).toBeInTheDocument();
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  expect(onClose).toHaveBeenCalledTimes(2);
});

test("Toggle is a switch", () => {
  const onChange = vi.fn();
  render(<Toggle checked={false} onChange={onChange} label="有効" />);
  const s = screen.getByRole("switch", { name: "有効" });
  fireEvent.click(s);
  expect(onChange).toHaveBeenCalledWith(true);
});

test("Seg selects one of two values", () => {
  const onChange = vi.fn();
  render(
    <Seg
      name="h1"
      value="mine"
      onChange={onChange}
      options={[
        { value: "mine", label: "自分" },
        { value: "theirs", label: "Gateway" },
      ]}
    />,
  );
  expect(screen.getByRole("radio", { name: "自分" })).toBeChecked();
  fireEvent.click(screen.getByRole("radio", { name: "Gateway" }));
  expect(onChange).toHaveBeenCalledWith("theirs");
});
