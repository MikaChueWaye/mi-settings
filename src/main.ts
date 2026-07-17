import { createApp } from "vue";
import App from "./App.vue";
import "./styles.css";

createApp(App).mount("#app");

// The app shell now paints rgba(13,15,20,0.72); clear the dark pre-load
// fallback so Mica shows through the transparent window.
document.documentElement.style.backgroundColor = "transparent";
