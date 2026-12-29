import { invoke } from "@tauri-apps/api/core";

export interface Account {
  state: "signedIn";
  /** With https and a slash at the end */
  server: string;
  userId: string;
  displayName: string;
}

export type AccountStatus = { state: "signedOut" } | { state: "signingIn" } | Account;

/** What the functions below reject with. Matches Error in nextcloud.rs. */
export type AccountError =
  /** Not a server address, or one with a name or password in it */
  | "invalidAddress"
  | "notHttps"
  /** No connection, or the server is down */
  | "unreachable"
  /** The certificate is not valid, for example self-signed */
  | "certificate"
  /** The server sends the app to another address, the user has to enter that one */
  | "redirected"
  | "notNextcloud"
  /** The server gives links to another address, usually a wrong proxy setting on the server */
  | "otherOrigin"
  | "noBrowser"
  /** Another login is running */
  | "busy"
  /** Not finished in the browser within 20 minutes */
  | "expired"
  | "cancelled"
  /** The server does not accept the app password */
  | "signedOut"
  /** The account could not be read from or written to this phone */
  | "storage";

export const accountStatus = () => invoke<AccountStatus>("account_status");

/**
 * Opens the browser and resolves once the user has signed in there. Android pauses the page
 * meanwhile, so also call accountStatus when the app comes back.
 */
export const startLogin = (server: string) => invoke<Account>("start_login", { server });

/** The running startLogin rejects with "cancelled" */
export const cancelLogin = () => invoke<void>("cancel_login");

/**
 * Removes the account from this phone, also when offline. False when the app password may
 * still work on the server, so the user can remove it in the Nextcloud security settings.
 */
export const signOut = () => invoke<boolean>("sign_out");
