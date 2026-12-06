!macro SetVoidrinthShortcutIcon shortcut
    !insertmacro IsShortcutTarget "${shortcut}" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 == 1
        !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
        ${If} $0 P<> 0
            ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}", .r1)'
            ${If} $1 P<> 0
                ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READWRITE})'
                ${IShellLink::SetIconLocation} $0 '("$INSTDIR\voidrinth-mark.ico", 0)'
                ${IPersistFile::Save} $1 '("${shortcut}", 1)'
                ${IUnknown::Release} $1 ""
            ${EndIf}
            ${IUnknown::Release} $0 ""
        ${EndIf}
    ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
    ; Use a separate icon path so Explorer doesn't reuse the old executable icon.
    !if "${STARTMENUFOLDER}" != ""
        !insertmacro SetVoidrinthShortcutIcon "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
    !endif
    !insertmacro SetVoidrinthShortcutIcon "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    !insertmacro SetVoidrinthShortcutIcon "$DESKTOP\${PRODUCTNAME}.lnk"
    !insertmacro UPDATEFILEASSOC
!macroend
