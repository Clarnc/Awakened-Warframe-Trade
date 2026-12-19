import { FormEvent } from "react";
import { Globe, LogIn } from "lucide-react";

interface SignInCardProps {
  inTauri: boolean;
  email: string;
  password: string;
  signingIn: boolean;
  subtitle?: string;
  onEmailChange: (value: string) => void;
  onPasswordChange: (value: string) => void;
  onSubmitCredentials: (e: FormEvent) => void;
  onSignInViaWebview: () => void;
}

export function SignInCard({
  inTauri,
  email,
  password,
  signingIn,
  subtitle,
  onEmailChange,
  onPasswordChange,
  onSubmitCredentials,
  onSignInViaWebview,
}: SignInCardProps) {
  return (
    <div className="card">
      <h2 style={{ marginBottom: 8 }}>Sign In to Warframe.market</h2>
      <p className="muted" style={{ marginBottom: 16 }}>
        {subtitle ??
          "Sign in with your Warframe.market account to manage orders, auctions, and direct messages. Items & overlay price checking work without signing in."}
      </p>

      <div style={{ display: "flex", flexDirection: "column", gap: 14, maxWidth: 420 }}>
        <button
          type="button"
          className="btn btn-primary"
          disabled={!inTauri || signingIn}
          onClick={onSignInViaWebview}
          style={{ width: "100%", padding: "10px 14px" }}
        >
          <Globe size={15} />
          {signingIn ? "Waiting for sign-in..." : "Sign in via Warframe.market"}
        </button>
        <div className="muted" style={{ fontSize: 11, marginTop: -8 }}>
          Recommended if you use Cloudflare WARP / VPN, or sign in with Steam, Discord, or Google.
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 10,
            color: "var(--text-muted)",
            fontSize: 11,
          }}
        >
          <div style={{ flex: 1, height: 1, background: "var(--border)" }} />
          <span>or sign in with email</span>
          <div style={{ flex: 1, height: 1, background: "var(--border)" }} />
        </div>

        <form className="form-grid" onSubmit={onSubmitCredentials}>
          <div className="field">
            <label htmlFor="wfm-email">Email</label>
            <input
              id="wfm-email"
              className="input"
              type="email"
              required
              value={email}
              onChange={(e) => onEmailChange(e.target.value)}
              placeholder="tenno@example.com"
            />
          </div>
          <div className="field">
            <label htmlFor="wfm-password">Password</label>
            <input
              id="wfm-password"
              className="input"
              type="password"
              required
              value={password}
              onChange={(e) => onPasswordChange(e.target.value)}
              placeholder="••••••••"
            />
          </div>
          <button className="btn" type="submit" disabled={!inTauri || signingIn}>
            <LogIn size={15} />
            {signingIn ? "Signing in..." : "Sign In"}
          </button>
        </form>
      </div>
    </div>
  );
}
