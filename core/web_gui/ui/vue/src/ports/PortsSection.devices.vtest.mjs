/* "Ports I share": a device of another address — the form, the row and the editor. */

import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises } from "@vue/test-utils";
import { api, ApiError } from "../core/api.ts";
import { baseConfig, baseState, mountSection } from "../testing/section.mjs";
import PortsSection from "./PortsSection.vue";

vi.mock("../core/api.ts", async (orig) => ({ ...(await orig()), api: vi.fn() }));

const APP = { port: 80, name: "site", for: "all" };
const DEV = { port: 8080, name: "cam", address: "192.168.1.50:80", for: "all" };
let mounted;

afterEach(() => { mounted.wrapper.unmount(); api.mockReset(); });

function mountPorts(devStatus = "ok") {
  api.mockImplementation(async (_m, _p, body) => ({ config: body.config, rev: 2 }));
  mounted = mountSection(PortsSection, {
    props: { slot: "main" },
    state: baseState({ ports: { published: [{ ...APP, proto: "tcp", local: "refused", device: null }, { ...DEV, proto: "tcp", local: devStatus, device: DEV.address }], network: [] } }),
    config: baseConfig({ ports: { published: [APP], devices: [DEV], opened: [] } }),
  });
  return mounted.wrapper;
}

const lastPut = () => api.mock.calls.at(-1)[2].config.ports;

describe("the row of a device", () => {
  it("device_row_shows_address_and_device_status", () => {
    const rows = mountPorts().findAll("#ports-own-tbody tr");
    expect(rows[1].get("[data-port-device]").text()).toBe("192.168.1.50:80");
    expect(rows[1].text()).toContain("the device answered");
    expect(rows[0].find("[data-port-device]").exists()).toBe(false);
    expect(rows[0].text()).toContain("no app answered");
  });

  it("the status of a silent device and of an unchecked one", () => {
    expect(mountPorts("refused").findAll("#ports-own-tbody tr")[1].text()).toContain("the device did not answer");
    mounted.wrapper.unmount();
    expect(mountPorts("unknown").findAll("#ports-own-tbody tr")[1].text()).toContain("not checked yet");
  });
});

describe("the form", () => {
  it("the address field shows with \"Another device\", with its hint; the port field shows the port of the address", async () => {
    const wrapper = mountPorts();
    expect(wrapper.find("[aria-label='Device address']").exists()).toBe(false);
    await wrapper.get("#port-add-source").setValue("device");
    expect(wrapper.get("[aria-label='Device address']").attributes("placeholder")).toBe("192.168.1.50:80");
    expect(wrapper.text()).toContain("Use the address of a device on your local network or on another VPN of this computer.");
    await wrapper.get("[aria-label='Device address']").setValue("192.168.1.9:22");
    expect(wrapper.get("#port-add-port").attributes("placeholder")).toBe("22");
  });

  it("a device with an empty port is saved with the port of the address, the form is cleared", async () => {
    const wrapper = mountPorts();
    await wrapper.get("#port-add-source").setValue("device");
    await wrapper.get("[aria-label='Device address']").setValue("192.168.1.9:22");
    await wrapper.get("#port-add-btn").trigger("click");
    await flushPromises();
    expect(lastPut().devices.at(-1)).toEqual({ port: 22, name: "", address: "192.168.1.9:22", for: "all" });
    expect(wrapper.find("[aria-label='Device address']").exists()).toBe(false);
  });

  it("a bad address shows the error in the alert and sends nothing", async () => {
    const wrapper = mountPorts();
    await wrapper.get("#port-add-source").setValue("device");
    await wrapper.get("[aria-label='Device address']").setValue("192.168.1.9");
    await wrapper.get("#port-add-btn").trigger("click");
    await flushPromises();
    expect(wrapper.get("#port-add-error").text()).toBe("Write an IPv4 address and a port, for example 192.168.1.50:80.");
    expect(api).not.toHaveBeenCalled();
  });

  it("the refusal of the node is shown at the form", async () => {
    const wrapper = mountPorts();
    api.mockRejectedValue(new ApiError(422, "invalid", "invalid", { fields: [{ path: "ports.devices", message: "This address is not allowed." }] }));
    await wrapper.get("#port-add-source").setValue("device");
    await wrapper.get("[aria-label='Device address']").setValue("172.16.0.1:81");
    await wrapper.get("#port-add-btn").trigger("click");
    await flushPromises();
    expect(wrapper.get("#port-add-error").text()).toBe("This address is not allowed.");
  });
});

describe("the editor", () => {
  async function openEditor(wrapper, key) {
    await wrapper.get(`[data-port-edit="${key}"]`).trigger("click");
  }

  it("a device row opens with its address; a change of the address sends one list", async () => {
    const wrapper = mountPorts();
    await openEditor(wrapper, "8080");
    const field = wrapper.get(".port-edit [aria-label='Device address']");
    expect(field.element.value).toBe("192.168.1.50:80");
    await field.setValue("10.0.0.2:81");
    await wrapper.get("[data-port-edit-save]").trigger("click");
    await flushPromises();
    expect(lastPut().devices).toEqual([{ ...DEV, address: "10.0.0.2:81" }]);
    expect(lastPut().published).toEqual([APP]);
  });

  it("\"This computer\" moves the row to ports.published in one request", async () => {
    const wrapper = mountPorts();
    await openEditor(wrapper, "8080");
    await wrapper.get(".port-edit select[aria-label='Share from']").setValue("this");
    await wrapper.get("[data-port-edit-save]").trigger("click");
    await flushPromises();
    expect(api).toHaveBeenCalledTimes(1);
    expect(lastPut().devices).toEqual([]);
    expect(lastPut().published).toEqual([APP, { port: 8080, name: "cam", for: "all" }]);
  });

  it("\"Another device\" with a bad address shows the error in the editor", async () => {
    const wrapper = mountPorts();
    await openEditor(wrapper, "80");
    await wrapper.get(".port-edit select[aria-label='Share from']").setValue("device");
    await wrapper.get(".port-edit [aria-label='Device address']").setValue("x");
    await wrapper.get("[data-port-edit-save]").trigger("click");
    await flushPromises();
    expect(wrapper.get(".port-edit [role='alert']").text()).toBe("Write an IPv4 address and a port, for example 192.168.1.50:80.");
    expect(api).not.toHaveBeenCalled();
  });

  it("\"Stop sharing\" of a device removes it from ports.devices only", async () => {
    const wrapper = mountPorts();
    await wrapper.get('[data-port-unpublish="8080"]').trigger("click");
    await flushPromises();
    expect(lastPut().devices).toEqual([]);
    expect(lastPut().published).toEqual([APP]);
  });
});
