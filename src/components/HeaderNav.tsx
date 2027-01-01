import { For } from "solid-js";
import { APP_NAV_ITEMS, type AppPage } from "../app/routes";

type HeaderNavProps = {
  activePage: AppPage;
  onNavigate: (page: AppPage) => void;
};

function HeaderNav(props: HeaderNavProps) {
  return (
    <header class="app-header">
      <span class="app-wordmark"><span class="app-mark" aria-hidden="true">I2</span>System-I2</span>
      <nav class="header-nav" aria-label="Разделы приложения">
        <For each={APP_NAV_ITEMS}>
          {(item) => (
            <button
              type="button"
              class="nav-button"
              classList={{ "is-active": props.activePage === item.id }}
              aria-current={props.activePage === item.id ? "page" : undefined}
              onClick={() => props.onNavigate(item.id)}
            >
              {item.label}
            </button>
          )}
        </For>
      </nav>
    </header>
  );
}

export default HeaderNav;
