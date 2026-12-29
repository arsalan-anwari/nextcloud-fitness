import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { followSystemAccent } from "./lib/ui/accent";

followSystemAccent();
mount(App, { target: document.getElementById("app")! });
