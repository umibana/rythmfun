# Sonos and NDX display

Approved direction: use the NDX upper screen for clock, weather and a compact Sonos now-playing panel. Remove numeric ring hints and give action symbols an outlined, raised appearance. Move weather attribution into Settings.

Photo correction: the music belongs in the previously unused lower rectangular band, below the 450-unit header, not between the clock and weather. Use a full-width horizontal strip at reference y=450–670, with artwork on the left and metadata/controls on the right. Keep the ring calibration and 450-unit header geometry unchanged. Restore the larger clock.

Further physical correction: cabinet lip masks the bottom of that band. Raise it by 80 reference units to y=370–590 and shorten the visible header to 370 units so navigation stays above music. Ring calibration remains fixed. Remove the duplicated footer hints in NDX mode and enlarge cards from 80cqw to 88cqw, reducing shell padding from 17% to 15%.

Controller toolbar: Back from content focuses the current top tab; previous/next traverses visible enabled header/music buttons, Confirm activates, Back returns to content. Activating Home/Settings enters their content and blurs the tab. Explicit Sonos actions preserve focus during polling and command execution. Existing physical button mappings remain unchanged.

Latest user correction: remove duplicated physical launcher actions as well as their guides. Only ring buttons8/2/6/4 are assigned to left/right/back/confirm respectively; buttons1/3/5/7 do nothing in the launcher. No direct playback or fullscreen shortcuts. Navigate those on-screen controls through the toolbar using the same four navigation buttons. Actual game input mappings remain unchanged.

Latest arrangement request: retain left at ring8 and confirm at ring4, place right beside left at ring1 and back beside confirm at ring5. Other switches remain inactive. Add on-screen Previous, volume down/up (5-point steps) and mute/unmute to the Sonos player. Volume is bounded0..100 and applies to the selected group; mute does not overwrite volume. Unsupported capabilities stay disabled. Keep the same four-button toolbar traversal.

Use local Sonos UPnP rather than making the cabinet an AirPlay receiver: the phone remains the source and Sonos remains the audio destination. Discover speakers via SSDP, read groups and their coordinators, poll metadata and available transport actions. Allow selecting a room/group and a manual IPv4 seed if multicast discovery fails. Remember selection locally. Never start playback or alter groups automatically.

Show art/title/artist, room and state. Controls are explicit and enabled only when advertised. Stale/unreachable data must clear; no fake songs. Animated bars indicate playback, are labelled decorative rather than a real audio spectrum, and respect reduced motion. No audio interception, accounts or cloud credentials.

Alternatives: cloud Sonos API requires authentication and a service; an AirPlay receiver changes the user's audio route. Local UPnP fits the existing native launcher best. Actual AirPlay metadata/control availability needs live verification.

The user explicitly authorized implementation without additional design/plan check-ins. Work in the existing checkout because it contains the active, uncommitted cabinet configuration; preserve unrelated changes. Do not commit others' changes or deploy over a running cabinet without verification.
