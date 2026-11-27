; Register handlers through OpenWithProgids. Tauri's NSIS association macro also
; sets the default ProgID for the extension.
!define TEXTLUME_CLASSES "Software\Classes"
!define TEXTLUME_CAPABILITIES "Software\com.textlume.app\Capabilities"

!macro TextlumeProgId PROGID DESCRIPTION
  WriteRegStr SHCTX "${TEXTLUME_CLASSES}\${PROGID}" "" "${DESCRIPTION}"
  WriteRegStr SHCTX "${TEXTLUME_CLASSES}\${PROGID}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr SHCTX "${TEXTLUME_CLASSES}\${PROGID}\shell\open" "FriendlyAppName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${TEXTLUME_CLASSES}\${PROGID}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
!macroend

!macro TextlumeRegisterExtension EXT PROGID
  WriteRegStr SHCTX "${TEXTLUME_CLASSES}\.${EXT}\OpenWithProgids" "${PROGID}" ""
  WriteRegStr SHCTX "${TEXTLUME_CAPABILITIES}\FileAssociations" ".${EXT}" "${PROGID}"
!macroend

!macro TextlumeUnregisterExtension EXT PROGID
  DeleteRegValue SHCTX "${TEXTLUME_CLASSES}\.${EXT}\OpenWithProgids" "${PROGID}"
  DeleteRegKey /ifempty SHCTX "${TEXTLUME_CLASSES}\.${EXT}\OpenWithProgids"
  !if "${PROGID}" == "TextlumeText"
    ; Pre-OpenWith installers saved the old class and made Textlume the
    ; extension fallback. Restore it only if our old fallback still owns it.
    ClearErrors
    ReadRegStr $R1 SHCTX "${TEXTLUME_CLASSES}\.${EXT}" "${PROGID}_backup"
    ${IfNot} ${Errors}
      ReadRegStr $R0 SHCTX "${TEXTLUME_CLASSES}\.${EXT}" ""
      ${If} $R0 == "${PROGID}"
        ${If} $R1 == ""
          DeleteRegValue SHCTX "${TEXTLUME_CLASSES}\.${EXT}" ""
        ${Else}
          WriteRegStr SHCTX "${TEXTLUME_CLASSES}\.${EXT}" "" "$R1"
        ${EndIf}
      ${EndIf}
      DeleteRegValue SHCTX "${TEXTLUME_CLASSES}\.${EXT}" "${PROGID}_backup"
    ${EndIf}
  !endif
!macroend

!macro TextlumeExtensions ACTION
  !insertmacro ${ACTION} "txt" "TextlumeText"
  !insertmacro ${ACTION} "md" "TextlumeText"
  !insertmacro ${ACTION} "markdown" "TextlumeText"
  !insertmacro ${ACTION} "log" "TextlumeText"
  !insertmacro ${ACTION} "csv" "TextlumeText"
  !insertmacro ${ACTION} "json" "TextlumeText"
  !insertmacro ${ACTION} "vcf" "Textlume.VCard"
!macroend

!macro TextlumeNotifyShell
  ; SHCNE_ASSOCCHANGED / SHCNF_IDLIST
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro TextlumeProgId "TextlumeText" "Textlume text document"
  !insertmacro TextlumeProgId "Textlume.VCard" "VCF / vCard"
  WriteRegStr SHCTX "${TEXTLUME_CAPABILITIES}" "ApplicationName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${TEXTLUME_CAPABILITIES}" "ApplicationDescription" "Textlume text editor"
  WriteRegStr SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}" "${TEXTLUME_CAPABILITIES}"
  !insertmacro TextlumeExtensions TextlumeRegisterExtension
  !insertmacro TextlumeNotifyShell
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro TextlumeExtensions TextlumeUnregisterExtension
  DeleteRegKey SHCTX "${TEXTLUME_CLASSES}\TextlumeText"
  DeleteRegKey SHCTX "${TEXTLUME_CLASSES}\Textlume.VCard"
  DeleteRegValue SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
  DeleteRegKey SHCTX "${TEXTLUME_CAPABILITIES}"
  !insertmacro TextlumeNotifyShell
!macroend
