import { Eye, EyeOff, RefreshCw } from "lucide-react";
import { useAuctionsController } from "../../controllers/useAuctionsController";
import type { AuthUser, MarketAuction } from "../../types/models";
import { AuctionCard } from "../auctions/AuctionCard";

interface MyAuctionsSectionProps {
  inTauri: boolean;
  authUser: AuthUser;
  onError: (msg: string | null) => void;
}

/** Pure declarative view for managing the signed-in user's active Warframe.market auctions. */
export function MyAuctionsSection({ inTauri, authUser, onError }: MyAuctionsSectionProps) {
  const c = useAuctionsController({
    inTauri,
    authUser,
    initialSubTab: "mine",
    onError,
  });

  const renderCard = (auction: MarketAuction) => (
    <AuctionCard
      key={auction.id}
      auction={auction}
      isMine={true}
      authIngameName={authUser.ingameName}
      weaponMap={c.weaponMap}
      attrMap={c.attrMap}
      isEditing={c.editingAuctionId === auction.id}
      editState={c.editState}
      saving={c.savingAuctionId === auction.id}
      bulkVisBusy={c.bulkVisBusy !== null}
      copied={c.copiedId === auction.id}
      onToggleVisibility={c.handleToggleAuctionVisibility}
      onStartEdit={c.startEditingAuction}
      onCancelEdit={() => c.setEditingAuctionId(null)}
      onChangeEdit={c.patchEditState}
      onSaveEdit={c.handleSaveAuctionEdit}
      onCloseAuction={c.handleCloseAuction}
      onCopyWhisper={c.copyAuctionWhisper}
    />
  );

  return (
    <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <div className="topbar" style={{ flexWrap: "wrap", gap: 8 }}>
        <div>
          <strong style={{ fontSize: 15 }}>
            Active Auctions for {authUser.ingameName} ({c.myAuctions.length})
          </strong>
          <p className="muted" style={{ fontSize: 12 }}>
            Manage your live Riven, Kuva Lich, and Tenet Sister contracts
          </p>
        </div>
        <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
          {c.myAuctions.length > 0 && (
            <>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={c.loadingMine || c.bulkVisBusy !== null}
                onClick={() => c.handleSetAllAuctionsVisibility(false)}
                title="Hide all open auctions on Warframe.market"
              >
                <EyeOff size={13} />
                {c.bulkVisBusy === "hide" ? "Hiding..." : "Hide All"}
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={c.loadingMine || c.bulkVisBusy !== null}
                onClick={() => c.handleSetAllAuctionsVisibility(true)}
                title="Show all open auctions on Warframe.market"
              >
                <Eye size={13} />
                {c.bulkVisBusy === "show" ? "Showing..." : "Show All"}
              </button>
            </>
          )}
          <button
            type="button"
            className="btn"
            style={{ padding: "5px 10px", fontSize: 12 }}
            disabled={c.loadingMine || c.bulkVisBusy !== null}
            onClick={c.loadMyAuctions}
          >
            <RefreshCw size={13} /> Refresh
          </button>
        </div>
      </div>

      {c.loadingMine ? (
        <p className="muted">Loading your auctions from Warframe.market...</p>
      ) : c.myAuctions.length === 0 ? (
        <p className="muted">No active auctions found on your Warframe.market profile.</p>
      ) : (
        c.myAuctions.map((a) => renderCard(a))
      )}
    </div>
  );
}
