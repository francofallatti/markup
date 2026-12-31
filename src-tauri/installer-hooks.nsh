; Completa la asociación de archivos que hace Tauri.
; "Markup.Document" es el `name` de fileAssociations en tauri.conf.json.

; Recuerda el programa anterior. El respaldo de Tauri se pierde al reinstalar,
; porque para entonces el predeterminado ya es Markup.
!macro MARKUP_REMEMBER EXT
  ReadRegStr $R0 HKCU "Software\Classes\.${EXT}" ""
  ${If} $R0 != "Markup.Document"
    WriteRegStr HKCU "Software\Classes\.${EXT}" "Markup.Document_original" "$R0"
  ${EndIf}
!macroend

; Suma Markup a "Abrir con", aunque otra app pase a ser la predeterminada.
!macro MARKUP_REGISTER EXT
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "Markup.Document" ""
!macroend

!macro MARKUP_UNREGISTER EXT
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "Markup.Document"
  DeleteRegValue HKCU "Software\Classes\.${EXT}" "Markup.Document_backup"
  ReadRegStr $R0 HKCU "Software\Classes\.${EXT}" ""
  ReadRegStr $R1 HKCU "Software\Classes\.${EXT}" "Markup.Document_original"
  DeleteRegValue HKCU "Software\Classes\.${EXT}" "Markup.Document_original"
  ${If} $R0 == "Markup.Document"
  ${OrIf} $R0 == ""
    ${If} $R1 == ""
      DeleteRegValue HKCU "Software\Classes\.${EXT}" ""
    ${Else}
      WriteRegStr HKCU "Software\Classes\.${EXT}" "" "$R1"
    ${EndIf}
  ${EndIf}
!macroend

!macro MARKUP_REFRESH_EXPLORER
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro MARKUP_REMEMBER "md"
  !insertmacro MARKUP_REMEMBER "markdown"
  !insertmacro MARKUP_REMEMBER "mdown"
  !insertmacro MARKUP_REMEMBER "mkd"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro MARKUP_REGISTER "md"
  !insertmacro MARKUP_REGISTER "markdown"
  !insertmacro MARKUP_REGISTER "mdown"
  !insertmacro MARKUP_REGISTER "mkd"
  !insertmacro MARKUP_REFRESH_EXPLORER
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; En una actualización la app sigue instalada.
  ${If} $UpdateMode <> 1
    !insertmacro MARKUP_UNREGISTER "md"
    !insertmacro MARKUP_UNREGISTER "markdown"
    !insertmacro MARKUP_UNREGISTER "mdown"
    !insertmacro MARKUP_UNREGISTER "mkd"
    !insertmacro MARKUP_REFRESH_EXPLORER
  ${EndIf}
!macroend
