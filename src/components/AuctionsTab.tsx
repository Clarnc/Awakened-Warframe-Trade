import { Plus, RefreshCw, Search, Skull } from "lucide-react";
import { useAuctionsController } from "../controllers/useAuctionsController";
import type { AuthUser, MarketAuction, ParsedRiven } from "../types/models";
import { AuctionCard } from "./auctions/AuctionCard";
import { CreateAuctionForm } from "./auctions/CreateAuctionForm";
import { LichSearchPanel } from "./auctions/LichSearchPanel";
import { SearchAuctionsPanel } from "./auctions/SearchAuctionsPanel";

interface AuctionsTabProps {
  inTauri: boolean;
  authUser: AuthUser | null;
  prefillRiven?: ParsedRiven | null;
  onPrefillConsumed?: () => void;
  onAuctionCreated?: () => void;
  onGoToSignIn: () => void;
  onWhisperOnWfm?: (
    username: string,
    message?: string,
    feedbackKey?: string,
    userId?: string | null,
  ) => void;
  onError: (msg: string | null) => void;
}

export function AuctionsTab({
  inTauri,
  authUser,
  prefillRiven,
  onPrefillConsumed,
  onAuctionCreated,
  onGoToSignIn,
  onWhisperOnWfm,
  onError,
}: AuctionsTabProps) {
  const c = useAuctionsController({
    inTauri,
    authUser,
    initialSubTab: "search",
    prefillRiven,
    onPrefillConsumed,
    onAuctionCreated,
    onWhisperOnWfm,
    onError,
  });

  const renderCard = (auction: MarketAuction) => (
    <AuctionCard
      key={auction.id}
      auction={auction}
      isMine={false}
      authIngameName={authUser?.ingameName}
      weaponMap={c.weaponMap}
      attrMap={c.attrMap}
      isEditing={false}
      editState={c.editState}
      saving={false}
      bulkVisBusy={false}
      copied={c.copiedId === auction.id}
      wfmCopied={c.copiedId === `wfm-${auction.id}`}
      onToggleVisibility={c.handleToggleAuctionVisibility}
      onStartEdit={c.startEditingAuction}
      onCancelEdit={() => c.setEditingAuctionId(null)}
      onChangeEdit={c.patchEditState}
      onSaveEdit={c.handleSaveAuctionEdit}
      onCloseAuction={c.handleCloseAuction}
      onCopyWhisper={c.copyAuctionWhisper}
      onWhisperOnWfm={c.whisperAuctionOnWfm}
    />
  );

  return (
    <>
      <div className="topbar">
        <div>
          <h1>Auctions</h1>
          <p className="muted">
            {c.weapons.length > 0
              ? `${c.weapons.length} Riven weapons & ${c.attributes.length} attributes cached locally`
              : "Sync Riven weapons & attributes to browse or list contracts"}
          </p>
        </div>
        <button
          className="btn"
          disabled={!inTauri || c.loadingCatalog}
          onClick={c.handleSyncCatalog}
        >
          <RefreshCw size={14} />
          {c.loadingCatalog ? "Syncing Riven Data..." : "Sync Riven Catalog"}
        </button>
      </div>

      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <button
          className={`btn ${c.subTab === "search" ? "btn-primary" : ""}`}
          onClick={() => c.setSubTab("search")}
        >
          <Search size={14} /> Search Riven Market
        </button>
        <button
          className={`btn ${c.subTab === "create" ? "btn-primary" : ""}`}
          onClick={() => c.setSubTab("create")}
        >
          <Plus size={14} /> Create Riven Auction
        </button>
        <button
          className={`btn ${c.subTab === "lich" ? "btn-primary" : ""}`}
          onClick={() => c.setSubTab("lich")}
        >
          <Skull size={14} /> Lich / Sister
        </button>
      </div>

      {c.subTab === "create" && (
        <div className="card">
          {!authUser ? (
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
              <p className="muted">Sign in first to create a Riven auction.</p>
              <button className="btn btn-primary" onClick={onGoToSignIn}>
                Sign In
              </button>
            </div>
          ) : (
            <CreateAuctionForm
              inTauri={inTauri}
              weapons={c.weapons}
              attributes={c.attributes}
              attrMap={c.attrMap}
              weaponQuery={c.weaponQuery}
              selectedWeapon={c.selectedWeapon}
              rivenName={c.rivenName}
              masteryLevel={c.masteryLevel}
              modRank={c.modRank}
              reRolls={c.reRolls}
              polarity={c.polarity}
              directSale={c.directSale}
              startingPrice={c.startingPrice}
              buyoutPrice={c.buyoutPrice}
              note={c.note}
              rivenAttrs={c.rivenAttrs}
              posting={c.posting}
              onWeaponQueryChange={c.setWeaponQuery}
              onSelectWeapon={c.setSelectedWeapon}
              onRivenNameChange={c.setRivenName}
              onDecodeName={c.handleDecodeRivenName}
              onMasteryChange={c.setMasteryLevel}
              onModRankChange={c.setModRank}
              onReRollsChange={c.setReRolls}
              onPolarityChange={c.setPolarity}
              onDirectSaleChange={c.setDirectSale}
              onStartingPriceChange={c.setStartingPrice}
              onBuyoutPriceChange={c.setBuyoutPrice}
              onNoteChange={c.setNote}
              onAttrsChange={c.setRivenAttrs}
              onSubmit={c.handleCreateAuction}
            />
          )}
        </div>
      )}

      {c.subTab === "search" && (
        <SearchAuctionsPanel
          inTauri={inTauri}
          weapons={c.weapons}
          attributes={c.attributes}
          searchWeaponQuery={c.searchWeaponQuery}
          searchWeapon={c.searchWeapon}
          searchPos1={c.searchPos1}
          searchPos2={c.searchPos2}
          searchPos3={c.searchPos3}
          searchNeg={c.searchNeg}
          rollFilter={c.rollFilter}
          minAllPosGrade={c.minAllPosGrade}
          minAvgPosGrade={c.minAvgPosGrade}
          minBestPosGrade={c.minBestPosGrade}
          searchPolicy={c.searchPolicy}
          statusFilter={c.statusFilter}
          searching={c.searching}
          totalCount={c.searchResults.length}
          filteredResults={c.filteredSearchResults}
          onWeaponQueryChange={c.setSearchWeaponQuery}
          onSelectWeapon={c.setSearchWeapon}
          onPos1Change={c.setSearchPos1}
          onPos2Change={c.setSearchPos2}
          onPos3Change={c.setSearchPos3}
          onNegChange={c.setSearchNeg}
          onRollFilterChange={c.setRollFilter}
          onMinAllPosGradeChange={c.setMinAllPosGrade}
          onMinAvgPosGradeChange={c.setMinAvgPosGrade}
          onMinBestPosGradeChange={c.setMinBestPosGrade}
          onClearGrades={c.clearGrades}
          onResetFilters={c.handleResetRivenSearchFilters}
          onPolicyChange={c.setSearchPolicy}
          onStatusFilterChange={c.setStatusFilter}
          onSubmit={c.handleSearchMarket}
          renderResultCard={renderCard}
        />
      )}

      {c.subTab === "lich" && (
        <LichSearchPanel
          inTauri={inTauri}
          authIngameName={authUser?.ingameName}
          auctionType={c.lichType}
          weapons={c.activeLichWeapons}
          loadingWeapons={c.loadingLichWeapons}
          weaponSlug={c.lichWeaponSlug}
          element={c.lichElement}
          damageMin={c.lichDamageMin}
          ephemeraFilter={c.lichEphemera}
          buyoutPolicy={c.lichPolicy}
          statusFilter={c.lichStatusFilter}
          searching={c.searchingLich}
          totalCount={c.lichResults.length}
          filteredResults={c.filteredLichResults}
          copiedId={c.copiedId}
          onChangeAuctionType={c.handleChangeLichType}
          onChangeWeaponSlug={c.setLichWeaponSlug}
          onChangeElement={c.setLichElement}
          onChangeDamageMin={c.setLichDamageMin}
          onChangeEphemeraFilter={c.setLichEphemera}
          onChangeBuyoutPolicy={c.setLichPolicy}
          onChangeStatusFilter={c.setLichStatusFilter}
          onResetFilters={c.handleResetLichFilters}
          onSubmit={c.handleSearchLichMarket}
          onCopyWhisper={c.copyLichWhisper}
          onWhisperOnWfm={c.whisperLichOnWfm}
        />
      )}
    </>
  );
}
