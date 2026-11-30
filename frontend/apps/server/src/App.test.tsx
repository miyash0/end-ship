import { render, screen } from "@testing-library/react";
import { App } from "./App";

test("shows the server list heading", () => {
  render(<App />);
  expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("サーバ");
});
