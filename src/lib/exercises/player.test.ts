import { createRawSnippet } from "svelte";
import { render } from "svelte/server";
import { expect, test } from "vitest";
import config from "../../../src-tauri/tauri.conf.json";
import ExerciseVideo from "./ExerciseVideo.svelte";
import { exercises } from "./exercises";
import { PLAYER, playerUrl, readError } from "./player";

test("every exercise has a video with its channel", () => {
  for (const { id, youtube_id, youtube_channel } of exercises) {
    expect(youtube_id, id).toMatch(/^[A-Za-z0-9_-]{11}$/);
    expect(youtube_channel, id).toBeTruthy();
  }
});

test("only an error message of the player counts as an error", () => {
  expect(readError('{"event":"onError","info":150,"channel":"widget","id":1}')).toBe(150);
  expect(readError('{"event":"onReady","info":null,"channel":"widget","id":1}')).toBeUndefined();
  for (const other of ["", "null", "hello", undefined, { event: "onError" }]) expect(readError(other)).toBeUndefined();
});

test("the player gets the address of the app and may load", () => {
  expect(new URL(playerUrl("VmqDIL2xzbk", "http://tauri.localhost")).searchParams.get("origin")).toBe("http://tauri.localhost");
  expect(config.app.security.csp).toContain(`frame-src ${PLAYER};`);
});

test("nothing comes from YouTube before a tap", () => {
  const children = createRawSnippet(() => ({ render: () => "<p>drawing</p>" }));
  const { head, body } = render(ExerciseVideo, {
    props: { id: "VmqDIL2xzbk", name: "Ab wheel", channel: "goodadvice.com", children }
  });
  expect(body).toMatch(/drawing[^]*Video[^]*goodadvice\.com/);
  expect(head + body).not.toMatch(/<iframe|<img|<link|src=/);
});
