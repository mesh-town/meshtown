/* "Shared ports" on Home: the counts, the empty text and the link to the ports tab of the main town. */

import { afterEach, describe, expect, it } from "vitest";
import { baseState, mountSection } from "../testing/section.mjs";
import SharedPortsCard from "./SharedPortsCard.vue";

let mounted;
afterEach(() => mounted.wrapper.unmount());

const rows = (n) => Array.from({ length: n }, (_, i) => ({ node: "bbbb2222", port: 8000 + i }));
const mountPorts = (network, published) => {
  const state = { ...baseState(), ports: { published: rows(published), network: rows(network) } };
  return (mounted = mountSection(SharedPortsCard, { state }));
};

describe("SharedPortsCard", () => {
  it("shows both counts with the plural", () => {
    const { wrapper } = mountPorts(2, 1);
    expect(wrapper.get("#home-ports-title").text()).toBe("Shared ports");
    expect(wrapper.get("#home-ports-line").text()).toBe("2 ports shared with you · 1 port you share");
  });

  it("uses the singular for one port shared with you", () => {
    const { wrapper } = mountPorts(1, 3);
    expect(wrapper.get("#home-ports-line").text()).toBe("1 port shared with you · 3 ports you share");
  });

  it("without ports tells how to share one", () => {
    const { wrapper } = mountPorts(0, 0);
    expect(wrapper.get("#home-ports-line").text()).toBe("Nobody has shared a port yet. To open a program of this computer to members, click Share port.");
  });

  it("links to the ports tab of the main town", () => {
    const { wrapper } = mountPorts(2, 1);
    const link = wrapper.get("#home-ports-open");
    expect(link.text()).toBe("Open Shared ports");
    expect(link.attributes("href")).toBe("#peers/main/services");
  });
});
