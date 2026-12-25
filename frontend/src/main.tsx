import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import App from "./routes/App.tsx";
import { createTheme, CssBaseline, ThemeProvider } from "@mui/material";
import Guild from "./routes/Guild.tsx";
import User from "./routes/User.tsx";
import Unselected from "./routes/Unselected.tsx";
import GuildMembers from "./routes/Members.tsx";
import Channel from "./routes/Channel.tsx";
import ConnectorProvider from "./components/ConnectorProvider.tsx";
import Login from "./routes/Login.tsx";

const theme = createTheme({
  colorSchemes: {
    dark: true,
  },
});

const router = createBrowserRouter([
  {
    path: "/",
    Component: Login,
  },
  {
    path: "/app",
    Component: App,
    children: [
      {
        index: true,
        Component: Unselected,
      },
      {
        path: "/app/guild/:guild",
        Component: Guild,
        children: [
          {
            index: true,
            Component: GuildMembers,
          },
          {
            path: "/app/guild/:guild/channel/:channel",
            Component: Channel,
          },
        ],
      },
      {
        path: "/app/user/:user",
        Component: User,
      },
    ],
  },
]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ThemeProvider theme={theme}>
      <CssBaseline />
      <ConnectorProvider>
        <RouterProvider router={router} />
      </ConnectorProvider>
    </ThemeProvider>
  </StrictMode>,
);
