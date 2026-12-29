/** Something from the database that can be loaded again at any moment. The old value stays until then. */
export class Loaded<T> {
  /** undefined until the first load */
  value = $state.raw<T>();
  failed = $state(false);
  #ask: () => Promise<T>;
  #started = 0;
  #shown = 0;

  constructor(ask: () => Promise<T>) {
    this.#ask = ask;
  }

  load = async () => {
    const load = ++this.#started;
    try {
      const value = await this.#ask();
      if (load < this.#shown) return;
      this.#shown = load;
      this.value = value;
      this.failed = false;
    } catch (error) {
      console.error(error);
      if (load > this.#shown) this.failed = true;
    }
  };
}
