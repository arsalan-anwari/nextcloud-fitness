export const PLAYER = "https://www.youtube-nocookie.com";

export function playerUrl(id: string, origin: string) {
  const options = { autoplay: "1", playsinline: "1", rel: "0", fs: "0", enablejsapi: "1", origin };
  return `${PLAYER}/embed/${id}?${new URLSearchParams(options)}`;
}

export const watchUrl = (id: string) => `https://www.youtube.com/watch?v=${id}`;

/** What YouTube's own iframe_api script sends, so its script does not have to run in the app */
export const QUESTIONS = [
  { event: "listening" },
  { event: "command", func: "addEventListener", args: ["onError"] }
].map((question) => JSON.stringify({ ...question, id: 1, channel: "widget" }));

/** The error code in a message of the player */
export function readError(message: unknown): number | undefined {
  try {
    const { event, info } = JSON.parse(String(message));
    return event === "onError" ? Number(info) : undefined;
  } catch {
    return undefined;
  }
}
