# Separate game editor and per-game audio

User approved a separate editor and requested building the complete current checkout and leaving one application executable on the desktop.

Compact game rows open a separate in-settings editor. Sections: General, Pantalla, Sonido, Controlador, Avanzado. Keep artwork, executable, order, scripts, card path, display and maimai tools. Preserve four-button navigation and portrait/Noron layouts. Changes keep the existing automatic save behavior.

Sound is a 0–100% amplitude base for each game. Missing settings preserve current behavior: Chunithm 50%, others 100%. The native in-game headphone controls continue to work. Never boost above the starting Windows level. Apply before launch; restore after the session including failed launch and forced game close. Manual Windows changes take precedence. Output-wide scope is explained in Sound.

Approaches: adding another inline dropdown would retain a crowded list; user chose compact list plus separate editor. A per-app Windows mixer does not cover exclusive audio, so extend the existing hardware-volume bridge with a launcher-managed session. Embed the helper in the executable and extract to application data, keeping desktop deployment to one exe. The session mutex prevents the legacy script helpers from double-applying volume.

Keep all current uncommitted work, including phone controls. Work in this checkout because the user explicitly wants their other edits included; do not reset or move them. Keep backups outside the desktop; replace only the identified launcher and move its existing desktop backups and loader to a deployment backup after verifying standalone support. Verify native/UI/JS/helper tests and compiled UI before deployment. Do not launch games or claim listening calibration.
