import { render, screen } from "@testing-library/react";
import { App } from "./App";
import { describe, expect, it } from "vitest";

describe("App shell", () => {
  it("renders the brand and credits", () => {
    render(<App />);
    expect(screen.getByText("Hyperlink")).toBeTruthy();
    expect(screen.getByText(/KeyLinker Protocol/i)).toBeTruthy();
    expect(screen.getByRole("button", { name: /ping/i })).toBeTruthy();
  });
});
