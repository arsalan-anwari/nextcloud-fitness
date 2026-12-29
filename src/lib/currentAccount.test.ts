import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import rust from "../../src-tauri/src/nextcloud.rs?raw";
import { ACCOUNT_ERRORS, shortServer, type AccountStatus } from "./account";
import { CurrentAccount } from "./currentAccount.svelte";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const signedIn: AccountStatus = {
  state: "signedIn",
  server: "https://cloud.example.com/",
  userId: "me",
  displayName: "Me Myself"
};
const signedOut: AccountStatus = { state: "signedOut" };
const signingIn: AccountStatus = { state: "signingIn" };

let status: AccountStatus;
let logins: PromiseWithResolvers<unknown>[];
let signOutAnswer: () => Promise<boolean>;

beforeEach(() => {
  status = signedOut;
  logins = [];
  signOutAnswer = async () => true;
  vi.spyOn(console, "error").mockImplementation(() => {});
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "account_status") return status;
    if (command === "sign_out") return signOutAnswer();
    if (command === "start_login") {
      status = signingIn;
      logins.push(Promise.withResolvers());
      return logins.at(-1)!.promise;
    }
    if (status === signingIn) status = signedOut;
  });
});

test("every error kind in Rust has a sentence", () => {
  const kinds = rust.match(/pub enum Error \{(.*?)\n\}/s)![1].match(/^ {4}\w+(?=,)/gm)!;
  expect(kinds.map((kind) => kind.trim().replace(/^./, (first) => first.toLowerCase())).sort()).toEqual(
    Object.keys(ACCOUNT_ERRORS).sort()
  );
  for (const text of Object.values(ACCOUNT_ERRORS)) expect(text).toMatch(/^[A-Z].{10,85}$/);
});

test("shows a server without https and the slash at the end", () => {
  expect(["https://a.nl/", " HTTPS://a.nl/cloud// ", "a.nl:8443"].map(shortServer)).toEqual([
    "a.nl",
    "a.nl/cloud",
    "a.nl:8443"
  ]);
});

test("finds the account while the answer of the login never comes", async () => {
  const account = new CurrentAccount();
  account.connect();
  await account.load();
  expect(account.status).toEqual(signingIn);
  status = signedIn;
  await account.load();
  expect(account.status).toEqual(signedIn);
});

test("a second tap does not start a second login", () => {
  const account = new CurrentAccount();
  account.connect();
  account.connect();
  expect(logins).toHaveLength(1);
});

test("shows why a login failed until the next one", async () => {
  const account = new CurrentAccount();
  const login = account.connect();
  status = signedOut;
  logins[0].reject("notHttps");
  await login;
  expect([account.status, account.problem]).toEqual([signedOut, ACCOUNT_ERRORS.notHttps]);
  account.connect();
  expect(account.problem).toBe("");
});

test("a cancelled login gives no error, also not in the next one", async () => {
  const account = new CurrentAccount();
  const first = account.connect();
  await account.cancel();
  expect([account.status, account.problem]).toEqual([signedOut, ""]);
  account.connect();
  logins[0].reject("cancelled");
  await first;
  expect([account.status, account.problem]).toEqual([signingIn, ""]);
});

test("cancelling just after success keeps the account", async () => {
  const account = new CurrentAccount();
  account.connect();
  status = signedIn;
  await account.cancel();
  expect(account.status).toEqual(signedIn);
});

test("an older status does not replace a newer one", async () => {
  const account = new CurrentAccount();
  const old = Promise.withResolvers<AccountStatus>();
  vi.mocked(invoke).mockReturnValueOnce(old.promise);
  const loading = account.load();
  account.connect();
  old.resolve(signedOut);
  await loading;
  expect(account.status).toEqual(signingIn);
});

test("an account that cannot be read counts as signed out", async () => {
  const account = new CurrentAccount();
  vi.mocked(invoke).mockRejectedValueOnce("storage");
  await account.load();
  expect([account.status, account.failed]).toEqual([signedOut, true]);
  status = signedIn;
  await account.load();
  expect([account.status, account.failed]).toEqual([signedIn, false]);
});

test("tells when the app password may still exist", async () => {
  const account = new CurrentAccount();
  await account.signOut();
  expect(account.notice).toBe("");
  signOutAnswer = async () => false;
  await account.signOut();
  expect(account.notice).toContain("Security");
  signOutAnswer = () => Promise.reject("storage");
  await account.signOut();
  expect(account.notice).toContain("Try again");
  account.connect();
  expect(account.notice).toBe("");
});
