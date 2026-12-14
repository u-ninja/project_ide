import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AppShell } from "./AppShell";

function setup() {
  render(
    <AppShell
      explorer={<div>explorer-slot</div>}
      editor={<div>editor-slot</div>}
      assistant={<div>assistant-slot</div>}
    />,
  );
}

describe("AppShell", () => {
  it("renders banner, navigation, main, two asides and contentinfo landmarks", () => {
    setup();
    expect(screen.getByRole("banner")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Activity" })).toBeInTheDocument();
    expect(screen.getByRole("main")).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "Explorer" })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: "AI assistant" })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo")).toBeInTheDocument();
  });

  it("places each slot in its region", () => {
    setup();
    expect(screen.getByRole("complementary", { name: "Explorer" })).toHaveTextContent("explorer-slot");
    expect(screen.getByRole("main")).toHaveTextContent("editor-slot");
    expect(screen.getByRole("complementary", { name: "AI assistant" })).toHaveTextContent("assistant-slot");
  });

  it("names the left region after what it shows", () => {
    render(<AppShell sidebarLabel="Search" explorer={<div />} editor={<div />} assistant={<div />} />);
    expect(screen.getByRole("complementary", { name: "Search" })).toBeInTheDocument();
  });

  it("gives icon-only toolbar and rail buttons accessible names", () => {
    setup();
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Search" })).toBeInTheDocument();
  });
});
