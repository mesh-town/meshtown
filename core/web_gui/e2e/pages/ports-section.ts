import type { Locator, Page } from '@playwright/test';

/** The "Shared ports" sub-tab of a network (port publishing); open it with `NetSubTabs`. */
export class PortsSection {
  readonly addPort: Locator;
  readonly addName: Locator;
  readonly addButton: Locator;
  readonly addProto: Locator;
  readonly audienceAll: Locator;
  readonly audienceNodes: Locator;
  readonly addSource: Locator;
  readonly addDevice: Locator;
  readonly ownBody: Locator;
  readonly netRows: Locator;

  constructor(private readonly page: Page) {
    // Field names are their placeholders ("port", "name (optional)"); exact — the "Ports shared with you" rows have a "port number on this computer" field.
    this.addPort = page.getByRole('spinbutton', { name: 'port', exact: true });
    this.addName = page.getByRole('textbox', { name: 'name (optional)' });
    this.addProto = page.getByRole('combobox', { name: 'protocol' });
    this.addButton = page.getByRole('button', { name: 'Share port', exact: true });
    this.addSource = page.getByRole('combobox', { name: 'Share from' });
    this.addDevice = page.getByRole('textbox', { name: 'Device address' });
    // The form "Share site" of the same page has an audience choice too, so the choice is taken by the id of the port form.
    this.audienceAll = page.locator('#port-add-audience-all');
    this.audienceNodes = page.locator('#port-add-audience-nodes');
    // Tables are told apart by their accessible name (`aria-label` on `<table>`).
    this.ownBody = page.getByRole('table', { name: 'Ports I share' });
    this.netRows = page
      .getByRole('table', { name: 'Ports shared with you' })
      .getByRole('row')
      .filter({ has: page.getByRole('button', { name: /^(Open on this computer|Close)$/ }) });
  }

  async publish(port: string, name: string, proto: 'tcp' | 'udp' = 'tcp'): Promise<void> {
    await this.addProto.selectOption(proto);
    await this.addPort.fill(port);
    await this.addName.fill(name);
    await this.addButton.click();
  }

  /** The node's checkbox in the "Selected members" list by node name (the label starts with the name). */
  audienceNode(name: string): Locator {
    return this.page.locator('#port-add-audience-list').getByRole('checkbox', { name: new RegExp(`^${name}`) });
  }

  localInput(row: Locator): Locator {
    return row.getByRole('spinbutton', { name: 'port number on this computer' });
  }

  openButton(row: Locator): Locator {
    return row.getByRole('button', { name: 'Open on this computer', exact: true });
  }

  changeButton(row: Locator): Locator {
    return row.getByRole('button', { name: 'Change port number', exact: true });
  }

  copyLocalButton(row: Locator, local: string): Locator {
    return row.getByRole('button', { name: `Copy address 127.0.0.1:${local}`, exact: true });
  }

  /** The row of a published port in "Ports I share" by number and protocol (the UDP one has a badge). */
  ownRow(port: string, proto: 'tcp' | 'udp'): Locator {
    const rows = this.ownBody.getByRole('row').filter({ hasText: port });
    return proto === 'udp' ? rows.filter({ has: this.udpBadge }) : rows.filter({ hasNot: this.udpBadge });
  }

  get udpBadge(): Locator {
    return this.page.locator('[data-port-proto="udp"]');
  }

  /** Card titles in page order. */
  cardTitles(): Locator {
    return this.page.locator('.card > h2');
  }

  closeButton(row: Locator): Locator {
    return row.getByRole('button', { name: 'Close', exact: true });
  }
}
