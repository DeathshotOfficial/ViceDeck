# Player detail and body controls

**Body shape → Extend player LOD** writes a distance for the current player through the game's entity API. It cannot select a texture mip or guarantee a particular mesh. A character near the camera may already use the best available model. On this PC Vodka logged a 1472 × 832 input for 1920 × 1080 output. A mesh change cannot increase that sample count.

Keep the camera, character, lighting, outfit and preset fixed. Toggle the option, wait a few seconds, then compare the face, hairline and edges of the clothing at the same distance. Repeat from farther away. Check `%LOCALAPPDATA%\ViceDeck\ViceDeck.log` for `player LOD:`. The readback confirms the distance only. A skipped request, unchanged value or subsequent game reset is useful evidence. Turning the switch off restores the original value if the override is still in effect.

[The implementation](deck/player_lod_game.rs) checks both handlers on 1.0.2.1. See the [getter](https://github.com/ragetools/vi-natives/blob/main/natives/ENTITY/GetEntityLodDist.md) and [setter](https://github.com/ragetools/vi-natives/blob/main/natives/ENTITY/SetEntityLodDist.md) in ragetools/vi-natives. The default is off for new installs. The preference is `deck.player_lod`.

For the shape comparison, use **Voluptuous** and **Full curves** separately. Full curves restores most of the original projection while keeping the width below the original preset. The previous Voluptuous shape remains available. Set Soft motion to zero for still comparisons. The `bodyshape observed/last write` lines compare the game's live positive control values with ViceDeck's last writes. A value present in the store does not prove the clothing mesh follows it.
