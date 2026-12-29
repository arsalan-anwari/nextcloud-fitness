import { accountStatus, cancelLogin, errorText, signOut, startLogin, type AccountStatus } from "./account";

/** One copy for all screens, because a login keeps running when its screen is closed */
export class CurrentAccount {
  /** undefined until the first load */
  status = $state.raw<AccountStatus>();
  /** The account could not be read, which counts as signed out */
  failed = $state(false);
  /** What the user typed */
  server = $state("");
  /** Why the last login failed */
  problem = $state("");
  /** What went wrong with signing out */
  notice = $state("");
  /** Takes a while when the server does not answer */
  signingOut = $state(false);
  #login = 0;
  #load = 0;

  load = async () => {
    const load = ++this.#load;
    let status: AccountStatus = { state: "signedOut" };
    let failed = false;
    try {
      status = await accountStatus();
    } catch (error) {
      console.error(error);
      failed = true;
    }
    if (load !== this.#load) return;
    this.status = status;
    this.failed = failed;
  };

  connect = async () => {
    if (this.status?.state === "signingIn") return;
    const login = ++this.#login;
    this.#load++;
    this.status = { state: "signingIn" };
    this.problem = "";
    this.notice = "";
    let problem = "";
    try {
      await startLogin(this.server);
    } catch (error) {
      problem = errorText(error);
    }
    if (login !== this.#login) return;
    this.problem = problem;
    await this.load();
  };

  /** Does nothing to a login that has just succeeded, so that one shows up as signed in */
  cancel = async () => {
    this.#login++;
    await cancelLogin();
    await this.load();
  };

  signOut = async () => {
    this.notice = "";
    this.signingOut = true;
    try {
      if (!(await signOut())) {
        this.notice = "Your app password may still work. Remove it in Nextcloud under Settings, Security";
      }
    } catch (error) {
      console.error(error);
      this.notice = "Signing out did not work. Try again";
    }
    await this.load();
    this.signingOut = false;
  };
}

export const currentAccount = new CurrentAccount();
