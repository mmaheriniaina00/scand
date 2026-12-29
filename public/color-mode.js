// Runs before the first paint, so that the loading page has the mode picked by the user.
// `useColorMode` takes over afterwards. A file rather than inline, for the CSP.
const mode = localStorage.getItem("color-mode");
if (mode === "light" || mode === "dark") document.documentElement.dataset.theme = mode;
