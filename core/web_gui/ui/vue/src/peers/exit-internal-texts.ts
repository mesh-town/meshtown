/* Texts of the "Internal network for exit users" field of the exit block. */

export const EXIT_INTERNAL_LABEL = "Internal network for exit users";
export const EXIT_INTERNAL_HINT = "Exit users can open the sites and address ranges in this list. Your computer finds these sites in the same way as your browser.";
export const EXIT_INTERNAL_RISK = "Each entry opens a part of your work or home network to exit users. Add only what you can share.";
export const EXIT_INTERNAL_FORMAT = "Write one entry on each line: a site, such as wiki.corp.example or *.corp.example, or an address range, such as 10.20.0.0/16. If a site has a private address, add the address range of these sites too.";
export const EXIT_INTERNAL_IFACE = "If you select a connection for exit traffic, internal sites can fail to open.";
export const EXIT_INTERNAL_SAVE = "Save the list";

/** A site of the list whose private address no range of the list covers. */
export interface UncoveredSite { name: string; address: string; range: string }

export const exitInternalUncoveredText = (s: UncoveredSite): string =>
  `${s.name} has the private address ${s.address}. This address is not in the list. To open this site, add ${s.range}.`;

export const exitInternalAddText = (s: UncoveredSite): string => `Add ${s.range}`;
