import { Box, type SxProps } from "@mui/material";
import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";

interface AnchorElement {
  element: Element;
  top: number;
}

export interface ChatScrollProps {
  children: ReactNode;
  spinner: ReactNode;
  loading: "top" | "bottom" | null;
  onLoadTop(): void;
  onLoadBottom(): void;
  stayAtBottom?: boolean;
  sx?: SxProps;
}

type SxArray<T extends object> = Extract<SxProps<T>, ReadonlyArray<unknown>>;

function mergeSx<T extends object>(
  ...allSx: (SxProps<T> | boolean | undefined | null)[]
): SxArray<T> {
  const result = [];
  for (const sx of allSx.flat()) {
    if (sx && sx !== true) {
      result.push(sx);
    }
  }
  return result;
}

export default function ChatScroll(props: ChatScrollProps) {
  const propsRef = useRef(props);
  // oxlint-disable-next-line react/refs
  propsRef.current = props;
  const boxRef = useRef<HTMLDivElement>(null);
  const topSentinelRef = useRef<HTMLDivElement>(null);
  const bottomSentinelRef = useRef<HTMLDivElement>(null);
  const anchorElementRef = useRef<AnchorElement>(null);
  const isBottom = useRef(false);
  const resizeObserverRef = useRef(
    // oxlint-disable-next-line react/refs
    new ResizeObserver((entries) => {
      for (const entry of entries) {
        if (isBottom.current && propsRef.current.stayAtBottom) {
          entry.target.scrollTop = entry.target.scrollHeight - entry.target.clientHeight;
        }
      }
    }),
  );
  useLayoutEffect(() => {
    if (boxRef.current) {
      if (isBottom.current && props.stayAtBottom) {
        boxRef.current.scrollTop = boxRef.current.scrollHeight - boxRef.current.clientHeight;
      } else if (anchorElementRef.current) {
        boxRef.current.scrollTop +=
          anchorElementRef.current.top -
          anchorElementRef.current.element.getBoundingClientRect().top;
      }
    }
  });
  const intersectionObserverRef = useRef(
    // oxlint-disable-next-line react/refs
    new IntersectionObserver((entries) => {
      let eitherIntersecting = false;
      for (const entry of entries) {
        if (entry.target === topSentinelRef.current) {
          if (entry.isIntersecting) {
            eitherIntersecting = true;
            const element = entry.target.nextElementSibling;
            if (element) {
              anchorElementRef.current = {
                element: element,
                top: element.getBoundingClientRect().top,
              };
            }
            if (propsRef.current.loading === null) {
              propsRef.current.onLoadTop();
              break;
            }
          }
        } else {
          isBottom.current = entry.isIntersecting;
          if (entry.isIntersecting) {
            eitherIntersecting = true;
            const element = entry.target.previousElementSibling;
            if (element) {
              anchorElementRef.current = {
                element: element,
                top: element.getBoundingClientRect().top,
              };
            }
            if (propsRef.current.loading === null) {
              propsRef.current.onLoadBottom();
              break;
            }
          }
        }
      }
      if (!eitherIntersecting) {
        anchorElementRef.current = null;
      }
    }),
  );
  useEffect(() => {
    const resizeObserver = resizeObserverRef.current;
    const intersectionObserver = intersectionObserverRef.current;
    return () => {
      resizeObserver.disconnect();
      intersectionObserver.disconnect();
    };
  }, []);
  const onBoxMount = (element: HTMLDivElement | null) => {
    boxRef.current = element;
    if (element === null) {
      return;
    }
    resizeObserverRef.current.observe(element);
  };
  const onTopSentinelMount = (element: HTMLDivElement | null) => {
    topSentinelRef.current = element;
    if (element !== null) {
      intersectionObserverRef.current.observe(element);
    }
  };
  const onBottomSentinelMount = (element: HTMLDivElement | null) => {
    bottomSentinelRef.current = element;
    if (element !== null) {
      intersectionObserverRef.current.observe(element);
    }
  };
  return (
    <Box sx={mergeSx({ overflowY: "auto" }, props.sx)} ref={onBoxMount}>
      {props.loading === "top" && props.spinner}
      <div ref={onTopSentinelMount} />
      {props.children}
      <div ref={onBottomSentinelMount} />
      {props.loading === "bottom" && props.spinner}
    </Box>
  );
}
