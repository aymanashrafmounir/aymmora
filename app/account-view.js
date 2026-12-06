import { accountLibrary, requestAccount, restoreLibrary } from './account-library.js';
import { state, useAccountLibrary } from './app-state.js';
import { el, iconButton } from './ui-elements.js';
import { mountIcons } from './vendor-ui.js';

function mountAccount() {
  const buttons = ['installPwaBtn', 'mobileInstallBtn'].map((id) => {
    const button = iconButton('user', 'Account', null, { className: 'btn btn-ghost icon-action account-button' });
    button.setAttribute('aria-haspopup', 'dialog');
    document.getElementById(id).before(button);
    return button;
  });
  const dialog = el('dialog', 'modal-dialog');
  dialog.setAttribute('aria-labelledby', 'account-title');
  dialog.innerHTML = `
    <div class="modal-card">
      <div class="modal-head">
        <h3 id="account-title">Account</h3>
        <button type="button" class="icon-btn" data-close aria-label="Close account dialog" data-icon="close"></button>
      </div>
      <div class="modal-body account-body">
        <form data-auth class="account-form">
          <label>Username<input class="search-input" name="username" required minlength="3" maxlength="32"
            pattern="[A-Za-z0-9_\\-]{3,32}" autocomplete="username" autocapitalize="none"></label>
          <label>Password<input class="search-input" name="password" type="password" required minlength="12"
            maxlength="128" autocomplete="current-password"></label>
          <div class="account-actions">
            <button type="submit" class="btn btn-primary" data-submit>Sign in</button>
            <button type="button" class="btn btn-ghost" data-switch>Create account</button>
          </div>
          <p class="section-sub">Your Albumaty likes and playlists sync across devices.</p>
        </form>
        <div data-member hidden>
          <p data-user></p>
          <button type="button" class="btn btn-secondary" data-logout>Sign out</button>
        </div>
        <p data-status role="status" hidden></p>
      </div>
    </div>`;
  mountIcons(dialog);
  const notice = el('p', 'account-sync-notice');
  notice.setAttribute('role', 'status');
  notice.hidden = true;
  document.body.append(dialog, notice);
  return { dialog, buttons, notice };
}

export function createAccountView({ onChange }) {
  const { dialog, buttons, notice } = mountAccount();
  const form = dialog.querySelector('[data-auth]');
  const member = dialog.querySelector('[data-member]');
  const user = dialog.querySelector('[data-user]');
  const status = dialog.querySelector('[data-status]');
  const submit = dialog.querySelector('[data-submit]');
  const switchMode = dialog.querySelector('[data-switch]');
  const logout = dialog.querySelector('[data-logout]');
  let mode = 'login';
  let busy = false;
  let revision = 0;
  let synced = '';
  let flight;

  function message(text) {
    status.textContent = text;
    status.hidden = !text;
  }

  function notify(text) {
    notice.textContent = text;
    notice.hidden = !text;
  }

  function setBusy(value) {
    busy = value;
    submit.disabled = switchMode.disabled = logout.disabled = value;
  }

  function showMember() {
    form.hidden = Boolean(state.accountName);
    member.hidden = !state.accountName;
    user.textContent = state.accountName ? `Signed in as ${state.accountName}` : '';
    buttons.forEach((button) => {
      button.title = state.accountName ? `Account: ${state.accountName}` : 'Sign in to Aymmora';
    });
  }

  function applyAccount(data) {
    if (data.username) {
      revision = data.revision;
      useAccountLibrary(data.username, restoreLibrary(data.library));
      synced = JSON.stringify(accountLibrary(state));
    } else if (state.accountName) {
      useAccountLibrary(null);
      synced = '';
    }
    showMember();
    onChange();
  }

  async function restore() {
    setBusy(true);
    try {
      applyAccount(await requestAccount());
    } catch (error) {
      if (error.status !== 401 && dialog.open) message('Could not connect to your account.');
    } finally {
      setBusy(false);
    }
  }

  async function saveChanges() {
    while (state.accountName) {
      const library = accountLibrary(state);
      const snapshot = JSON.stringify(library);
      if (snapshot === synced) return true;
      try {
        const result = await requestAccount('/library', 'PUT', { username: state.accountName, revision, library });
        revision = result.revision;
        synced = snapshot;
        notify('');
      } catch (error) {
        if (error.status === 409) {
          try {
            applyAccount(await requestAccount());
            notify('Library updated on another device. Please repeat your last change.');
          } catch {
            notify('Could not refresh the library. Open Account to retry.');
          }
        } else if (error.status === 401) {
          applyAccount({ username: null });
          notify('Your session ended. Sign in and try the library change again.');
        } else {
          notify(error.status === 400 ? error.message : 'Library changes are pending. Open Account to retry.');
        }
        return false;
      }
    }
    return true;
  }

  function sync() {
    if (!flight && state.accountName) {
      flight = saveChanges().finally(() => { flight = undefined; });
    }
    return flight ?? Promise.resolve(true);
  }

  function setMode(value) {
    mode = value;
    const register = mode === 'register';
    submit.textContent = register ? 'Create account' : 'Sign in';
    switchMode.textContent = register ? 'Back to sign in' : 'Create account';
    form.elements.password.autocomplete = register ? 'new-password' : 'current-password';
    message('');
  }

  buttons.forEach((button) => button.addEventListener('click', () => {
    setMode('login');
    showMember();
    dialog.showModal();
    if (state.accountName) sync();
  }));
  dialog.querySelector('[data-close]').addEventListener('click', () => dialog.close());
  switchMode.addEventListener('click', () => setMode(mode === 'login' ? 'register' : 'login'));
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    message('');
    const prior = mode === 'register' ? accountLibrary(state) : null;
    try {
      const credentials = Object.fromEntries(new FormData(form));
      applyAccount(await requestAccount(`/${mode}`, 'POST', credentials));
      if (prior && (prior.likedTracks.length || prior.playlists.length)) {
        Object.assign(state, restoreLibrary(prior));
        onChange();
        await sync();
      }
      form.reset();
      dialog.close();
    } catch (error) {
      message(error.status ? error.message : 'Could not connect to your account.');
    } finally {
      setBusy(false);
    }
  });
  logout.addEventListener('click', async () => {
    if (busy) return;
    setBusy(true);
    try {
      if (!await sync()) {
        message('Your latest library change did not sync. Try signing out again.');
        return;
      }
      applyAccount(await requestAccount('/logout', 'POST', { username: state.accountName }));
      notify('');
      dialog.close();
    } catch {
      message('Could not sign out. Please try again.');
    } finally {
      setBusy(false);
    }
  });
  window.addEventListener('online', sync);
  return { restore, sync };
}
