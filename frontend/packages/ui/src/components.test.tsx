import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { act } from "react";
import {
  Button,
  ConfirmModal,
  IconButton,
  Modal,
  ProgressLine,
  Seg,
  StatusIcon,
  ThemeToggle,
  ToastProvider,
  Toggle,
  initMotion,
  initTheme,
  loadMotion,
  loadTheme,
  nextTheme,
  useMotion,
  useTheme,
  useToast,
} from "./index";

test("IconButton has an accessible name and its own tooltip", () => {
  const onClick = vi.fn();
  render(<IconButton icon="plus" label="追加" onClick={onClick} />);
  const b = screen.getByRole("button", { name: "追加" });
  expect(b).not.toHaveAttribute("title");
  expect(screen.getByText("追加", { selector: ".tip" })).toBeInTheDocument();
  fireEvent.click(b);
  expect(onClick).toHaveBeenCalledOnce();
});

test("Modal closes on Escape and with the close button, after the 100ms exit", () => {
  vi.useFakeTimers();
  const onClose = vi.fn();
  render(
    <Modal title="構成の変更" onClose={onClose} closeLabel="閉じる">
      <p>本文</p>
    </Modal>,
  );
  expect(screen.getByRole("dialog", { name: "構成の変更" })).toBeInTheDocument();
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  expect(onClose).not.toHaveBeenCalled();
  expect(document.querySelector(".scrim")).toHaveAttribute("data-leaving");
  vi.advanceTimersByTime(100);
  expect(onClose).toHaveBeenCalledOnce();
  vi.useRealTimers();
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

test("theme switching animates colors even with reduced motion", () => {
  document.documentElement.dataset.motion = "reduce";
  function H() {
    const { setTheme } = useTheme();
    return (
      <button type="button" onClick={() => setTheme("dark")}>
        go
      </button>
    );
  }
  render(<H />);
  fireEvent.click(screen.getByRole("button", { name: "go" }));
  expect(document.documentElement).toHaveClass("theme-switching");
  delete document.documentElement.dataset.motion;
  delete document.documentElement.dataset.theme;
  localStorage.clear();
});

describe("motion setting", () => {
  afterEach(() => {
    localStorage.clear();
    delete document.documentElement.dataset.motion;
  });

  test("is saved and applied to the root before rendering", () => {
    function H() {
      const { motion, setMotion } = useMotion();
      return (
        <button type="button" onClick={() => setMotion("reduce")}>
          {motion}
        </button>
      );
    }
    render(<H />);
    fireEvent.click(screen.getByRole("button", { name: "auto" }));
    expect(document.documentElement.dataset.motion).toBe("reduce");
    expect(loadMotion()).toBe("reduce");
    delete document.documentElement.dataset.motion;
    initMotion();
    expect(document.documentElement.dataset.motion).toBe("reduce");
  });
});

describe("Modal", () => {
  test("focuses the first input, traps Tab, and returns focus to the opener", () => {
    function H() {
      return (
        <>
          <button type="button" id="open">
            開く
          </button>
          <Modal title="m" onClose={() => {}} closeLabel="閉じる">
            <input type="text" aria-label="名前" />
            <button type="button">OK</button>
          </Modal>
        </>
      );
    }
    const opener = document.createElement("button");
    document.body.append(opener);
    opener.focus();
    const { unmount } = render(<H />);
    const input = screen.getByRole("textbox", { name: "名前" });
    expect(input).toHaveFocus();
    const ok = screen.getByRole("button", { name: "OK" });
    ok.focus();
    fireEvent.keyDown(document, { key: "Tab" });
    expect(screen.getByRole("button", { name: "閉じる" })).toHaveFocus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(ok).toHaveFocus();
    unmount();
    expect(opener).toHaveFocus();
    opener.remove();
  });

  test("only the top modal handles Escape", async () => {
    const outer = vi.fn();
    const inner = vi.fn();
    const { rerender } = render(
      <Modal title="outer" onClose={outer} closeLabel="x1">
        <p>.</p>
      </Modal>,
    );
    rerender(
      <>
        <Modal title="outer" onClose={outer} closeLabel="x1">
          <p>.</p>
        </Modal>
        <Modal title="inner" onClose={inner} closeLabel="x2">
          <p>.</p>
        </Modal>
      </>,
    );
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(inner).toHaveBeenCalledOnce());
    expect(outer).not.toHaveBeenCalled();
  });
});

describe("Button", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  test("busy blocks clicks, and shows the spinner only after 400ms", () => {
    const onClick = vi.fn();
    render(
      <Button busy onClick={onClick}>
        保存
      </Button>,
    );
    const b = screen.getByRole("button", { name: "保存" });
    expect(b).toHaveAttribute("aria-busy", "true");
    fireEvent.click(b);
    expect(onClick).not.toHaveBeenCalled();
    const swap = b.querySelector(".swap");
    expect(swap).toHaveAttribute("data-on", "a");
    act(() => {
      vi.advanceTimersByTime(401);
    });
    expect(swap).toHaveAttribute("data-on", "b");
  });

  test("a disabled button gives its reason", () => {
    render(
      <Button disabled reason="同期中です">
        起動
      </Button>,
    );
    expect(screen.getByRole("button", { name: "起動" })).toHaveAccessibleDescription("同期中です");
  });
});

describe("StatusIcon", () => {
  test("announces the state, and opens the note on click", () => {
    render(<StatusIcon kind="warn" icon="up" label="未反映の変更あり" note="変更 3 件" />);
    const b = screen.getByRole("button", { name: "未反映の変更あり" });
    expect(b).toHaveAttribute("aria-expanded", "false");
    expect(b).toHaveAccessibleDescription(/変更 3 件/);
    fireEvent.click(b);
    expect(b).toHaveAttribute("aria-expanded", "true");
    fireEvent.keyDown(document, { key: "Escape" });
    expect(b).toHaveAttribute("aria-expanded", "false");
  });

  test("without a note it is a plain status", () => {
    render(<StatusIcon kind="ok" icon="check" label="準備完了" />);
    expect(screen.getByRole("status")).toHaveTextContent("準備完了");
  });
});

test("ProgressLine is a progressbar with a value text", () => {
  render(<ProgressLine icon="down" label="ダウンロード" value={42.4} valueText="3 / 8 件" />);
  const p = screen.getByRole("progressbar", { name: "ダウンロード" });
  expect(p).toHaveAttribute("aria-valuenow", "42");
  expect(p).toHaveAttribute("aria-valuetext", "ダウンロード 3 / 8 件");
  expect(p).toHaveTextContent("42%");
});

describe("Toast", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  function H() {
    const t = useToast();
    return (
      <>
        <button
          type="button"
          onClick={() => t.success("保存した", { label: "元に戻す", onClick: undoFn })}
        >
          ok
        </button>
        <button type="button" onClick={() => t.error("失敗した")}>
          ng
        </button>
      </>
    );
  }
  const undoFn = vi.fn();

  test("success fades after 5s, and a new toast replaces the old", () => {
    render(
      <ToastProvider closeLabel="閉じる">
        <H />
      </ToastProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "ok" }));
    expect(screen.getByRole("status")).toHaveTextContent("保存した");
    fireEvent.click(screen.getByRole("button", { name: "元に戻す" }));
    expect(undoFn).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "ok" }));
    fireEvent.click(screen.getByRole("button", { name: "ng" }));
    expect(screen.queryByText("保存した")).toBeNull();
    expect(screen.getByRole("alert")).toHaveTextContent("失敗した");
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.getByRole("alert")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("a success toast goes away by itself", () => {
    render(
      <ToastProvider closeLabel="閉じる">
        <H />
      </ToastProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "ok" }));
    act(() => {
      vi.advanceTimersByTime(5200);
    });
    expect(screen.queryByRole("status")).toBeNull();
  });
});

describe("ConfirmModal", () => {
  test("focuses cancel first, and cancel is on the left", () => {
    const onConfirm = vi.fn();
    render(
      <ConfirmModal
        title="削除"
        body="失われます"
        cancelLabel="やめる"
        confirmLabel="削除する"
        closeLabel="閉じる"
        onCancel={() => {}}
        onConfirm={onConfirm}
      />,
    );
    const cancel = screen.getByRole("button", { name: "やめる" });
    expect(cancel).toHaveFocus();
    const del = screen.getByRole("button", { name: "削除する" });
    expect(cancel.compareDocumentPosition(del) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.click(del);
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  test("requireText unlocks the danger button only on an exact match", () => {
    render(
      <ConfirmModal
        title="削除"
        body="失われます"
        cancelLabel="やめる"
        confirmLabel="削除する"
        closeLabel="閉じる"
        onCancel={() => {}}
        onConfirm={() => {}}
        requireText={{ label: "Gateway ID", value: "survival" }}
      />,
    );
    const del = screen.getByRole("button", { name: "削除する" });
    expect(del).toBeDisabled();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "survival" } });
    expect(del).toBeEnabled();
  });
});
