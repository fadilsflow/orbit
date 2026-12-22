import { createRootRoute, createRoute, createRouter, RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@orbit/ui/styles.css";
import "@xterm/xterm/css/xterm.css";
import "./fonts/terminal.css";
import "./workspace.css";
import { App } from "./App.tsx";

const root = createRootRoute({ component: App });
const home = createRoute({ getParentRoute: () => root, path: "/" });
const settings = createRoute({ getParentRoute: () => root, path: "/settings" });
const control = createRoute({ getParentRoute: () => root, path: "/control" });
const projectsRoute = createRoute({ getParentRoute: () => root, path: "/projects" });
const tasksRoute = createRoute({ getParentRoute: () => root, path: "/tasks" });
const router = createRouter({
  routeTree: root.addChildren([home, settings, control, projectsRoute, tasksRoute]),
});
declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
const mount = document.getElementById("root");
if (!mount) throw new Error("Missing #root element");
createRoot(mount).render(
  <StrictMode>
    <RouterProvider router={router} />
  </StrictMode>,
);
