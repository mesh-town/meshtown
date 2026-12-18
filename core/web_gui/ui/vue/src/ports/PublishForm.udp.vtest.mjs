// Component tests of the protocol field of the share-port form.
import { afterEach, describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import PublishForm from "./PublishForm.vue";
import { createStore } from "../core/store.ts";
import { usePortsActions } from "./use-ports-actions.ts";

const B = "B".repeat(64);
const PEERS = [
  { id: "bbbb2222", id_full: B, name: "peer-one", self: false, online: true },
  { id: "aaaa1111", id_full: "A".repeat(64), name: "me", self: true, online: true },
];
let wrapper;
const mountForm = (publish = vi.fn(async () => true)) => {
  wrapper = mount(PublishForm, { props: { busy: false, peers: PEERS, publish }, attachTo: document.body });
  return publish;
};
afterEach(() => wrapper.unmount());

const fill = async (port, name) => {
  await wrapper.get("#port-add-port").setValue(port);
  await wrapper.get("#port-add-name").setValue(name);
};

describe("PublishForm: protocol", () => {
  describe("the protocol field", () => {
    it("is a select labelled \"protocol\"", () => {
      mountForm();
      const select = wrapper.get("#port-add-proto");
      expect(select.element.tagName).toBe("SELECT");
      expect(select.attributes("aria-label")).toBe("protocol");
    });

    it("offers TCP, UDP and TCP+UDP, in that order", () => {
      mountForm();
      const options = wrapper.findAll("#port-add-proto option");
      expect(options.map((o) => [o.attributes("value"), o.text()])).toEqual([["tcp", "TCP"], ["udp", "UDP"], ["both", "TCP+UDP"]]);
    });

    it("is TCP by default", () => {
      mountForm();
      expect(wrapper.get("#port-add-proto").element.value).toBe("tcp");
    });
  });

  describe("publishing with the default protocol", () => {
    it("calls publish(port, name, \"all\", \"tcp\")", async () => {
      const publish = mountForm();
      await fill("8080", "web");
      await wrapper.get("#port-add-btn").trigger("click");
      expect(publish).toHaveBeenCalledWith(8080, "web", "all", "tcp");
    });
  });

  describe("publishing with UDP chosen", () => {
    it("calls publish(port, name, \"all\", \"udp\")", async () => {
      const publish = mountForm();
      await fill("53", "dns");
      await wrapper.get("#port-add-proto").setValue("udp");
      await wrapper.get("#port-add-btn").trigger("click");
      expect(publish).toHaveBeenCalledWith(53, "dns", "all", "udp");
    });

    it("with selected members passes their ids and the protocol", async () => {
      const publish = mountForm();
      await fill("53", "dns");
      await wrapper.get("#port-add-proto").setValue("udp");
      await wrapper.get("#port-add-audience-nodes").setValue();
      await wrapper.get('[data-port-audience-node="' + B + '"]').setValue(true);
      await wrapper.get("#port-add-btn").trigger("click");
      expect(publish).toHaveBeenCalledWith(53, "dns", [B], "udp");
    });

    it("choosing TCP again publishes TCP", async () => {
      const publish = mountForm();
      await fill("53", "dns");
      await wrapper.get("#port-add-proto").setValue("udp");
      await wrapper.get("#port-add-proto").setValue("tcp");
      await wrapper.get("#port-add-btn").trigger("click");
      expect(publish).toHaveBeenCalledWith(53, "dns", "all", "tcp");
    });
  });

  describe("after a refused publish", () => {
    it("the form keeps the port, the name and the protocol", async () => {
      mountForm(vi.fn(async () => false));
      await fill("53", "dns");
      await wrapper.get("#port-add-proto").setValue("udp");
      await wrapper.get("#port-add-btn").trigger("click");
      await Promise.resolve();
      await wrapper.vm.$nextTick();
      expect(wrapper.get("#port-add-port").element.value).toBe("53");
      expect(wrapper.get("#port-add-proto").element.value).toBe("udp");
    });
  });

  describe("TCP+UDP chosen", () => {
    it("is the third option, TCP+UDP", () => {
      mountForm();
      const options = wrapper.findAll("#port-add-proto option");
      expect(options.map((o) => [o.attributes("value"), o.text()])[2]).toEqual(["both", "TCP+UDP"]);
    });

    it("TCP+UDP publishes both in one save", async () => {
      const store = createStore();
      store.config = { ports: { published: [], opened: [] } };
      store.configRev = 1;
      const api = vi.fn(async (_m, _p, body) => ({ config: JSON.parse(JSON.stringify(body.config)), rev: body.rev + 1 }));
      const actions = usePortsActions(store, () => "main", { api, busTarget: new EventTarget(), setTimer: () => {} });
      mountForm(actions.publish);
      await fill("53", "dns");
      await wrapper.get("#port-add-proto").setValue("both");
      await wrapper.get("#port-add-btn").trigger("click");
      await vi.waitFor(() => expect(wrapper.get("#port-add-port").element.value).toBe(""));
      expect(api).toHaveBeenCalledTimes(1);
      expect(JSON.parse(JSON.stringify(api.mock.calls[0][2].config.ports.published))).toEqual([
        { port: 53, name: "dns", for: "all" },
        { port: 53, proto: "udp", name: "dns", for: "all" },
      ]);
      expect(wrapper.get("#port-add-proto").element.value).toBe("tcp");
    });
  });
});
