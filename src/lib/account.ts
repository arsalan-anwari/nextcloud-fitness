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

export const ACCOUNT_ERRORS: Record<AccountError, string> = {
  invalidAddress: "Enter an address like cloud.example.com",
  notHttps: "The address must start with https://",
  unreachable: "No answer from this server. Check the address and your connection",
  certificate: "This server's certificate is not valid",
  redirected: "This server uses another address. Enter that one",
  notNextcloud: "This is not a Nextcloud server. Check the address",
  otherOrigin: "This server is set up for another address. Enter that one or ask its administrator",
  noBrowser: "No browser found. Install one and try again",
  busy: "You are already signing in. Cancel that first",
  expired: "That took too long. Try again",
  cancelled: "Signing in was stopped. Try again",
  signedOut: "The server refused the sign-in. Try again",
  storage: "This phone could not read or save your account. Connect again"
};

export const errorText = (error: unknown) =>
  ACCOUNT_ERRORS[error as AccountError] ?? "Something went wrong. Try again";

export const shortServer = (server: string) => server.trim().replace(/^https:\/\//i, "").replace(/\/+$/, "");
