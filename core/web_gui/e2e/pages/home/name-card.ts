import type { Locator, Page } from '@playwright/test';
import { NetSubTabs } from '../net-subtabs';

export interface ToggleLayout {
  toggleIsFirstChild: boolean;
  justifyContent: string;
}

/** "This computer": the line on Home (state and a "Change" link) and the name and switch in Towns → This computer. */
export class HomeNameCard {
  /** The one line on Home: the state text and the link. */
  readonly homeLine: Locator;
  readonly changeLink: Locator;
  readonly nameField: Locator;
  readonly nameStatus: Locator;
  readonly exitToggle: Locator;
  /** The toggle row: it has no role in the markup, so this is the checkbox itself, and `layout()` measures the row. */
  readonly exitToggleRow: Locator;
  private readonly subs: NetSubTabs;

  constructor(private readonly page: Page) {
    this.subs = new NetSubTabs(page);
    this.homeLine = page.locator('#home-computer-line');
    this.changeLink = page.locator('#home-computer-change');
    this.nameField = page.locator('#you-name');
    // anchor — id: the block has several `role="status"` paragraphs; the status of exactly this field is needed
    this.nameStatus = page.locator('#you-name-status');
    this.exitToggle = page.locator('#you-exit-toggle');
    this.exitToggleRow = this.exitToggle;
  }

  /** Follows the "Change" link of Home to Towns → This computer. */
  async openFromHome(): Promise<void> {
    await this.changeLink.click();
    await this.subs.tab('device').waitFor({ state: 'visible' });
    await this.nameField.waitFor({ state: 'visible' });
  }

  /** Fills in the name and confirms with Enter — autosave, as in `case_21`. */
  async rename(name: string): Promise<void> {
    await this.nameField.fill(name);
    await this.nameField.press('Enter');
  }

  /** Clears the name field and leaves it (blur) — the node substitutes a random name. */
  async clearAndBlur(): Promise<void> {
    await this.nameField.fill('');
    await this.nameField.blur();
  }

  /** The toggle is not the first child of the row, and `justify-content` (computed style — cannot be expressed with a locator). */
  async layout(): Promise<ToggleLayout> {
    return this.exitToggle.evaluate((el) => {
      const row = el.closest('label');
      return {
        toggleIsFirstChild: row?.firstElementChild?.classList.contains('toggle') ?? false,
        justifyContent: row ? getComputedStyle(row).justifyContent : '',
      };
    });
  }
}
