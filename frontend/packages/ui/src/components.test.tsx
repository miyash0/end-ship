import { fireEvent, render, screen } from "@testing-library/react";
import {
  IconButton,
  Modal,
  Seg,
  ThemeToggle,
  Toggle,
  initTheme,
  loadTheme,
  nextTheme,
  useTheme,
} from "./index";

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

describe("ThemeToggle", () => {
  afterEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.theme;
  });

  function Harness() {
    const { theme, systemDark, setTheme } = useTheme();
    return (
      <ThemeToggle
        theme={theme}
        systemDark={systemDark}
        label={`テーマ: ${theme}`}
        onClick={() => setTheme(nextTheme(theme))}
      />
    );
  }

  test("cycles auto, light and dark, and remembers the choice", () => {
    render(<Harness />);
    const b = screen.getByRole("button", { name: "テーマ: auto" });
    expect(b).toHaveAttribute("data-auto");
    expect(b).toHaveAttribute("data-icon", "sun");
    expect(document.documentElement.dataset.theme).toBeUndefined();

    fireEvent.click(b);
    expect(b).toHaveAccessibleName("テーマ: light");
    expect(b).not.toHaveAttribute("data-auto");
    expect(b).toHaveAttribute("data-icon", "sun");
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement).toHaveClass("theme-switching");

    fireEvent.click(b);
    expect(b).toHaveAccessibleName("テーマ: dark");
    expect(b).toHaveAttribute("data-icon", "moon");
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(loadTheme()).toBe("dark");

    fireEvent.click(b);
    expect(b).toHaveAccessibleName("テーマ: auto");
    expect(document.documentElement.dataset.theme).toBeUndefined();
    expect(loadTheme()).toBe("auto");
  });

  test("auto shows the moon when the system is dark", () => {
    render(<ThemeToggle theme="auto" systemDark label="x" onClick={() => {}} />);
    const b = screen.getByRole("button", { name: "x" });
    expect(b).toHaveAttribute("data-icon", "moon");
    expect(b).toHaveAttribute("data-auto");
  });

  test("initTheme applies the saved theme before rendering", () => {
    localStorage.setItem("end-ship.theme", "dark");
    initTheme();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });
});
