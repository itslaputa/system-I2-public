import { createEffect, on, type ParentProps } from "solid-js";
import type { AppPage } from "../app/routes";
import HeaderNav from "../components/HeaderNav";

type MainLayoutProps = ParentProps<{
  activePage: AppPage;
  onNavigate: (page: AppPage) => void;
}>;

function MainLayout(props: MainLayoutProps) {
  let main: HTMLElement | undefined;
  createEffect(on(() => props.activePage, () => main?.scrollTo({ top: 0 })));

  return (
    <div class="app-shell">
      <HeaderNav activePage={props.activePage} onNavigate={props.onNavigate} />
      <main class="app-main" ref={main}>{props.children}</main>
    </div>
  );
}

export default MainLayout;
