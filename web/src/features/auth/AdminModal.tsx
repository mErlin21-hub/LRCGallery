import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Database,
  HardDriveDownload,
  Lock,
  LogOut,
  ShieldCheck,
  ShieldOff,
  Trash2,
  Tv,
  UserPlus,
  Users,
  X,
} from 'lucide-react';
import {
  approveDevicePin,
  clearPendingOutbox,
  createHouseholdUser,
  deleteHouseholdUser,
  fetchAdminStatus,
  fetchUsers,
  loginUser,
  logoutUser,
  setupOwner,
  triggerBackup,
  updateAdminSettings,
} from '../../api/client';
import type { AuthStatusResponse } from '../../api/types';
import { formatBytes } from '../../lib/format';

interface AdminModalProps {
  open: boolean;
  authStatus?: AuthStatusResponse;
  onClose: () => void;
}

export function AdminModal({ open, authStatus, onClose }: AdminModalProps) {
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<'sync' | 'users' | 'tv'>('sync');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [noticeMsg, setNoticeMsg] = useState<string | null>(null);

  // Login / Setup fields
  const [username, setUsername] = useState('');
  const [displayName, setDisplayName] = useState('');
  const [password, setPassword] = useState('');

  // Create family user fields
  const [newUser, setNewUser] = useState('');
  const [newDisplay, setNewDisplay] = useState('');
  const [newPass, setNewPass] = useState('');
  const [newRole, setNewRole] = useState<'family' | 'tv' | 'owner'>('family');

  // TV Pairing PIN
  const [tvPin, setTvPin] = useState('');

  const isOwner = Boolean(
    authStatus?.setup_required || authStatus?.user?.role === 'owner'
  );
  const needsLogin = Boolean(authStatus?.auth_enforced && !authStatus?.user);

  const adminQuery = useQuery({
    queryKey: ['admin-status'],
    queryFn: fetchAdminStatus,
    enabled: open && isOwner,
  });

  const usersQuery = useQuery({
    queryKey: ['admin-users'],
    queryFn: fetchUsers,
    enabled: open && isOwner && !authStatus?.setup_required && tab === 'users',
  });

  const refreshAuthAndData = async () => {
    await queryClient.invalidateQueries({ queryKey: ['auth-status'] });
    await queryClient.invalidateQueries({ queryKey: ['admin-status'] });
    await queryClient.invalidateQueries({ queryKey: ['photos'] });
    await queryClient.invalidateQueries({ queryKey: ['facets'] });
    await queryClient.invalidateQueries({ queryKey: ['buckets'] });
  };

  const loginMut = useMutation({
    mutationFn: () => loginUser({ username, password }),
    onSuccess: async () => {
      setErrorMsg(null);
      setPassword('');
      await refreshAuthAndData();
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Login failed'),
  });

  const setupMut = useMutation({
    mutationFn: () =>
      setupOwner({
        username: username || 'owner',
        display_name: displayName || 'Owner',
        password,
      }),
    onSuccess: async () => {
      setErrorMsg(null);
      setNoticeMsg('Owner account created. Family login protection is now active.');
      setPassword('');
      await refreshAuthAndData();
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Setup failed'),
  });

  const logoutMut = useMutation({
    mutationFn: logoutUser,
    onSuccess: async () => {
      await refreshAuthAndData();
    },
  });

  const toggleBackSyncMut = useMutation({
    mutationFn: (enabled: boolean) => updateAdminSettings({ back_sync_enabled: enabled }),
    onSuccess: (res) => {
      setErrorMsg(null);
      queryClient.setQueryData(['admin-status'], res);
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Update failed'),
  });

  const clearOutboxMut = useMutation({
    mutationFn: clearPendingOutbox,
    onSuccess: async (res) => {
      setNoticeMsg(`Discarded ${res.cleared} pending outbox item(s).`);
      await queryClient.invalidateQueries({ queryKey: ['admin-status'] });
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Clear failed'),
  });

  const backupMut = useMutation({
    mutationFn: triggerBackup,
    onSuccess: async (res) => {
      setNoticeMsg(`Snapshot saved: ${res.filename}`);
      await queryClient.invalidateQueries({ queryKey: ['admin-status'] });
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Backup failed'),
  });

  const createUserMut = useMutation({
    mutationFn: () =>
      createHouseholdUser({
        username: newUser,
        display_name: newDisplay || newUser,
        password: newPass,
        role: newRole,
      }),
    onSuccess: async () => {
      setErrorMsg(null);
      setNoticeMsg(`Created ${newRole} account "${newUser}".`);
      setNewUser('');
      setNewDisplay('');
      setNewPass('');
      await queryClient.invalidateQueries({ queryKey: ['admin-users'] });
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Create user failed'),
  });

  const deleteUserMut = useMutation({
    mutationFn: deleteHouseholdUser,
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ['admin-users'] });
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Delete user failed'),
  });

  const approveTvMut = useMutation({
    mutationFn: () => approveDevicePin(tvPin),
    onSuccess: () => {
      setErrorMsg(null);
      setNoticeMsg(`Approved TV pairing code ${tvPin}.`);
      setTvPin('');
    },
    onError: (e) => setErrorMsg(e instanceof Error ? e.message : 'Approval failed'),
  });

  if (!open && !needsLogin) return null;

  // Full-screen Login Gate when auth is enforced and user is logged out
  if (needsLogin) {
    return (
      <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#0a0a0c] p-4">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            loginMut.mutate();
          }}
          className="w-full max-w-sm space-y-4 rounded-3xl border border-zinc-800 bg-[#121217] p-6 shadow-2xl"
        >
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-2xl bg-amber-400/15 text-amber-400">
              <Lock className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-lg font-semibold text-zinc-100">LRCGallery Sign In</h1>
              <p className="text-xs text-zinc-400">Enter your household account credentials</p>
            </div>
          </div>

          {errorMsg && (
            <div className="rounded-xl border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
              {errorMsg}
            </div>
          )}

          <div className="space-y-3 text-xs">
            <label className="block space-y-1">
              <span className="text-zinc-400">Username</span>
              <input
                type="text"
                required
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-sm text-zinc-100 focus:border-amber-400/60 focus:outline-none"
              />
            </label>
            <label className="block space-y-1">
              <span className="text-zinc-400">Password</span>
              <input
                type="password"
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-sm text-zinc-100 focus:border-amber-400/60 focus:outline-none"
              />
            </label>
          </div>

          <button
            type="submit"
            disabled={loginMut.isPending}
            className="w-full rounded-xl bg-amber-400 py-2.5 text-sm font-semibold text-zinc-950 transition hover:bg-amber-300 disabled:opacity-60"
          >
            {loginMut.isPending ? 'Signing in…' : 'Sign In'}
          </button>
        </form>
      </div>
    );
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-3 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="flex max-h-[88vh] w-full max-w-xl flex-col overflow-hidden rounded-3xl border border-zinc-800 bg-[#111115] shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-4">
          <div>
            <h2 className="text-base font-semibold text-zinc-100">
              {isOwner ? 'Catalog Safety & Household Admin' : 'Account'}
            </h2>
            <p className="text-xs text-zinc-400">
              {authStatus?.setup_required
                ? 'Open household mode (create an Owner password under Users to enforce sign-in)'
                : `Signed in as ${authStatus?.user?.display_name} (${authStatus?.user?.role})`}
            </p>
          </div>
          <div className="flex items-center gap-2">
            {authStatus?.user && (
              <button
                type="button"
                onClick={() => logoutMut.mutate()}
                className="flex items-center gap-1 rounded-xl border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800"
              >
                <LogOut className="h-3.5 w-3.5" />
                Sign out
              </button>
            )}
            <button
              type="button"
              aria-label="Close modal"
              onClick={onClose}
              className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        {isOwner ? (
          <>
            {/* Tabs */}
            <div className="flex gap-1 border-b border-zinc-800/80 px-5 py-2.5 text-xs">
              {[
                { id: 'sync' as const, label: 'Back-Sync & Backups', icon: Database },
                { id: 'users' as const, label: 'Users & Access', icon: Users },
                { id: 'tv' as const, label: 'Pair TV App', icon: Tv },
              ].map((item) => {
                const Icon = item.icon;
                const active = tab === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => {
                      setTab(item.id);
                      setErrorMsg(null);
                      setNoticeMsg(null);
                    }}
                    className={`flex items-center gap-1.5 rounded-xl px-3 py-1.5 font-medium transition ${
                      active
                        ? 'bg-zinc-800 text-zinc-100'
                        : 'text-zinc-400 hover:text-zinc-200'
                    }`}
                  >
                    <Icon className="h-3.5 w-3.5" />
                    {item.label}
                  </button>
                );
              })}
            </div>

            <div className="flex-1 space-y-4 overflow-y-auto p-5 text-xs">
              {errorMsg && (
                <div className="rounded-xl border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-rose-300">
                  {errorMsg}
                </div>
              )}
              {noticeMsg && (
                <div className="rounded-xl border border-emerald-500/40 bg-emerald-500/10 px-3 py-2 text-emerald-300">
                  {noticeMsg}
                </div>
              )}

              {tab === 'sync' && (
                <>
                  {/* Back-Sync Kill Switch Card */}
                  <div className="space-y-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-start gap-2.5">
                        {adminQuery.data?.back_sync_enabled ? (
                          <ShieldCheck className="mt-0.5 h-5 w-5 shrink-0 text-amber-400" />
                        ) : (
                          <ShieldOff className="mt-0.5 h-5 w-5 shrink-0 text-emerald-400" />
                        )}
                        <div>
                          <div className="text-sm font-semibold text-zinc-100">
                            Back-Sync to Lightroom Classic
                          </div>
                          <p className="mt-0.5 text-zinc-400 leading-relaxed">
                            Master server kill switch. When OFF, Lightroom cannot pull ratings or
                            favorites back into your catalog. Both this switch and the Lightroom
                            plugin switch must be ON to sync back.
                          </p>
                        </div>
                      </div>

                      <button
                        type="button"
                        disabled={toggleBackSyncMut.isPending || !adminQuery.data}
                        onClick={() =>
                          toggleBackSyncMut.mutate(!adminQuery.data?.back_sync_enabled)
                        }
                        className={`shrink-0 rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
                          adminQuery.data?.back_sync_enabled
                            ? 'bg-amber-400 text-zinc-950 hover:bg-amber-300'
                            : 'border border-emerald-500/40 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500/25'
                        }`}
                      >
                        {adminQuery.data?.back_sync_enabled ? 'ON (Active)' : 'OFF (Safe Default)'}
                      </button>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-zinc-800 pt-3">
                      <span className="text-zinc-400">
                        Pending queued changes:{' '}
                        <strong className="text-zinc-100">
                          {adminQuery.data?.pending_outbox ?? 0}
                        </strong>
                      </span>
                      <button
                        type="button"
                        disabled={
                          clearOutboxMut.isPending ||
                          (adminQuery.data?.pending_outbox ?? 0) === 0
                        }
                        onClick={() => clearOutboxMut.mutate()}
                        className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-zinc-300 hover:bg-zinc-700 disabled:opacity-40"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Discard Pending Queue
                      </button>
                    </div>
                  </div>

                  {/* Database & Snapshots */}
                  <div className="space-y-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
                    <div className="flex items-center justify-between">
                      <div>
                        <div className="text-sm font-semibold text-zinc-100">
                          Database Snapshots (VACUUM INTO)
                        </div>
                        <div className="text-zinc-400">
                          {(adminQuery.data?.total_photos ?? 0).toLocaleString()} photos • DB size{' '}
                          {formatBytes(adminQuery.data?.db_size_bytes ?? 0)}
                        </div>
                      </div>
                      <button
                        type="button"
                        disabled={backupMut.isPending}
                        onClick={() => backupMut.mutate()}
                        className="flex items-center gap-1.5 rounded-xl bg-zinc-100 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-white disabled:opacity-60"
                      >
                        <HardDriveDownload className="h-3.5 w-3.5" />
                        {backupMut.isPending ? 'Backing up…' : 'Backup Now'}
                      </button>
                    </div>

                    {adminQuery.data && adminQuery.data.backups.length > 0 ? (
                      <ul className="max-h-32 space-y-1 overflow-y-auto border-t border-zinc-800 pt-2 font-mono text-[11px] text-zinc-400">
                        {adminQuery.data.backups.map((b) => (
                          <li key={b}>{b}</li>
                        ))}
                      </ul>
                    ) : (
                      <p className="border-t border-zinc-800 pt-2 text-zinc-500">
                        Nightly automatic snapshots run every 24h; no manual snapshots created yet.
                      </p>
                    )}
                  </div>
                </>
              )}

              {tab === 'users' && (
                <>
                  {authStatus?.setup_required ? (
                    <form
                      onSubmit={(e) => {
                        e.preventDefault();
                        setupMut.mutate();
                      }}
                      className="space-y-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4"
                    >
                      <div className="text-sm font-semibold text-zinc-100">
                        Create Owner Account (Enable Household Login)
                      </div>
                      <p className="text-zinc-400">
                        Once you create an Owner password, anonymous visitors will see a sign-in
                        screen and you can create read-only Family accounts.
                      </p>
                      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                        <input
                          type="text"
                          required
                          placeholder="Username (e.g. owner)"
                          value={username}
                          onChange={(e) => setUsername(e.target.value)}
                          className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none"
                        />
                        <input
                          type="text"
                          placeholder="Display name"
                          value={displayName}
                          onChange={(e) => setDisplayName(e.target.value)}
                          className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none"
                        />
                      </div>
                      <input
                        type="password"
                        required
                        minLength={6}
                        placeholder="Password (min 6 characters)"
                        value={password}
                        onChange={(e) => setPassword(e.target.value)}
                        className="w-full rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none"
                      />
                      <button
                        type="submit"
                        disabled={setupMut.isPending}
                        className="rounded-xl bg-amber-400 px-4 py-2 font-semibold text-zinc-950 hover:bg-amber-300"
                      >
                        {setupMut.isPending ? 'Creating…' : 'Enable Auth & Create Owner'}
                      </button>
                    </form>
                  ) : (
                    <>
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          createUserMut.mutate();
                        }}
                        className="space-y-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4"
                      >
                        <div className="flex items-center gap-1.5 text-sm font-semibold text-zinc-100">
                          <UserPlus className="h-4 w-4 text-amber-400" />
                          Add Family / TV User
                        </div>
                        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                          <input
                            type="text"
                            required
                            placeholder="Username"
                            value={newUser}
                            onChange={(e) => setNewUser(e.target.value)}
                            className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:outline-none"
                          />
                          <input
                            type="text"
                            placeholder="Display Name"
                            value={newDisplay}
                            onChange={(e) => setNewDisplay(e.target.value)}
                            className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:outline-none"
                          />
                          <input
                            type="password"
                            required
                            minLength={6}
                            placeholder="Password (min 6 chars)"
                            value={newPass}
                            onChange={(e) => setNewPass(e.target.value)}
                            className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:outline-none"
                          />
                          <select
                            value={newRole}
                            onChange={(e) =>
                              setNewRole(e.target.value as 'family' | 'tv' | 'owner')
                            }
                            className="rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 text-zinc-100 focus:outline-none"
                          >
                            <option value="family">Family (Browse + ♥ Favorites)</option>
                            <option value="tv">TV (Read-Only Showcase)</option>
                            <option value="owner">Owner (Full Access)</option>
                          </select>
                        </div>
                        <button
                          type="submit"
                          disabled={createUserMut.isPending}
                          className="rounded-xl bg-amber-400 px-3.5 py-2 font-semibold text-zinc-950 hover:bg-amber-300"
                        >
                          Add Account
                        </button>
                      </form>

                      <div className="space-y-2 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
                        <div className="font-semibold text-zinc-200">Household Accounts</div>
                        {(usersQuery.data ?? []).map((u) => (
                          <div
                            key={u.id}
                            className="flex items-center justify-between rounded-xl border border-zinc-800 bg-zinc-950/60 px-3 py-2"
                          >
                            <div>
                              <span className="font-medium text-zinc-100">{u.display_name}</span>
                              <span className="ml-2 text-zinc-500">@{u.username}</span>
                              <span className="ml-2 rounded-md bg-zinc-800 px-1.5 py-0.5 text-[10px] uppercase text-zinc-300">
                                {u.role}
                              </span>
                            </div>
                            {u.id !== authStatus?.user?.id && (
                              <button
                                type="button"
                                aria-label={`Delete ${u.username}`}
                                onClick={() => deleteUserMut.mutate(u.id)}
                                className="rounded-lg p-1 text-zinc-500 hover:bg-zinc-800 hover:text-rose-400"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            )}
                          </div>
                        ))}
                      </div>
                    </>
                  )}
                </>
              )}

              {tab === 'tv' && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    approveTvMut.mutate();
                  }}
                  className="space-y-3 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4"
                >
                  <div className="text-sm font-semibold text-zinc-100">
                    Approve Apple TV / Android TV Pairing PIN
                  </div>
                  <p className="text-zinc-400">
                    Enter the 6-digit PIN displayed on your TV screen (for example{' '}
                    <code className="text-zinc-200">482-910</code>) to grant access without typing
                    passwords with a TV remote.
                  </p>
                  {authStatus?.setup_required ? (
                    <p className="text-amber-300">
                      Create an Owner account under "Users & Access" first before pairing TV apps.
                    </p>
                  ) : (
                    <div className="flex gap-2">
                      <input
                        type="text"
                        required
                        placeholder="123-456"
                        value={tvPin}
                        onChange={(e) => setTvPin(e.target.value)}
                        className="flex-1 rounded-xl border border-zinc-800 bg-zinc-950 px-3 py-2 font-mono text-sm tracking-widest text-zinc-100 focus:border-amber-400/60 focus:outline-none"
                      />
                      <button
                        type="submit"
                        disabled={approveTvMut.isPending}
                        className="rounded-xl bg-amber-400 px-4 py-2 font-semibold text-zinc-950 hover:bg-amber-300"
                      >
                        Approve TV
                      </button>
                    </div>
                  )}
                </form>
              )}
            </div>
          </>
        ) : (
          <div className="p-5 text-xs text-zinc-400">
            You are browsing with a <strong className="text-zinc-200">{authStatus?.user?.role}</strong>{' '}
            account. Tap ♥ on any photo to save it to Family Favorites.
          </div>
        )}
      </div>
    </div>
  );
}
