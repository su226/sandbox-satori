import {
  Box,
  Button,
  Checkbox,
  FormControlLabel,
  Snackbar,
  Stack,
  TextField,
  Typography,
} from "@mui/material";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useLocation, useNavigate } from "react-router";
import { useConnector } from "../contexts";
import type { RequestResult } from "../events";

export default function Login() {
  const rememberedToken = localStorage.getItem("sandbox-satori-token");
  const hasRememberedToken = rememberedToken !== null;
  const [token, setToken] = useState(rememberedToken ?? "");
  const [remember, setRemember] = useState(hasRememberedToken);
  const [loading, setLoading] = useState(hasRememberedToken);
  const triedAutoLogin = useRef(false);
  const [snackbarOpen, setSnackbarOpen] = useState(false);
  const [snackbarMessage, setSnackbarMessage] = useState("");
  const connector = useConnector();
  const navigate = useNavigate();
  const location = useLocation();

  const afterLogin = useCallback(
    (result: RequestResult) => {
      if (result.success) {
        navigate(location.state?.back ?? "/app");
      } else {
        setSnackbarOpen(true);
        setSnackbarMessage(result.message);
        setLoading(false);
      }
    },
    [navigate, location],
  );

  useEffect(() => {
    if (triedAutoLogin.current) {
      return;
    }
    triedAutoLogin.current = true;
    const rememberedToken = localStorage.getItem("sandbox-satori-token");
    if (rememberedToken !== null) {
      connector.connect(rememberedToken).then((result) => {
        // 不在自动登录开始时清除记住的 Token，等到自动登录失败时才清除，防止自动登录过程中关闭页面
        // 意外丢失登录状态。
        if (!result.success && result.code === "INVALID_TOKEN") {
          localStorage.removeItem("sandbox-satori-token");
        }
        afterLogin(result);
      });
    }
  }, [connector, afterLogin]);

  const manualLogin = () => {
    setLoading(true);
    // 手动登录时，先清除保存的 Token，否则本次未记住 Token 而之前记住了 Token 时之前记住的 Token
    // 不会被清除。
    localStorage.removeItem("sandbox-satori-token");
    connector.connect(token).then((result) => {
      // 登录成功后再记住 Token。
      if (result.success && remember) {
        localStorage.setItem("sandbox-satori-token", token);
      }
      afterLogin(result);
    });
  };

  const onKeyUp = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Enter") {
      manualLogin();
    }
  };

  return (
    <Box
      sx={{
        minHeight: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        flexDirection: "column",
        padding: 2,
        textAlign: "center",
      }}
    >
      <Stack spacing={2} sx={{ maxWidth: "100%" }}>
        <Typography variant="h2" component="h1">
          sandbox-satori
        </Typography>
        <TextField
          label="Token"
          disabled={loading}
          type="password"
          value={token}
          onChange={(event) => setToken(event.target.value)}
          onKeyUp={onKeyUp}
          helperText="若忘记 Token，可查看配置文件"
        />
        <FormControlLabel
          control={
            <Checkbox checked={remember} onChange={(event) => setRemember(event.target.checked)} />
          }
          disabled={loading}
          label="记住 Token"
        />
        <Button variant="contained" disabled={loading} onClick={manualLogin}>
          登录
        </Button>
        <Snackbar
          anchorOrigin={{ vertical: "bottom", horizontal: "center" }}
          open={snackbarOpen}
          autoHideDuration={6000}
          onClose={() => setSnackbarOpen(false)}
          message={snackbarMessage}
        />
      </Stack>
    </Box>
  );
}
