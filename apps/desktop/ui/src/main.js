import "virtual:plancraft-tokens.css";
import { mount } from "svelte";
import App from "./App.svelte";

const panel = window.location.hash.replace("#", "") || "side";
mount(App, { target: document.getElementById("app"), props: { panel } });
