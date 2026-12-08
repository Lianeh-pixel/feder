; Gemeinsamer Windows-Installer (setup.exe) für alle drei Feder-Apps, gebaut mit NSIS.
; Installiert für den aktuellen Benutzer (keine Admin-Rechte) Feder Text, Feder Tabelle und
; Feder Folie nach %LOCALAPPDATA%\Programs\Feder\<App>, legt für jede App eine Startmenü- und
; Desktop-Verknüpfung an und trägt „Feder Office“ unter „Apps & Features“ zum Deinstallieren ein.
;
; Aufruf (alle Werte Pflicht):
;   makensis /DAPP_VERSION=1.0.7 /DTEXT_DIR=<portabler Ordner> /DTABELLE_DIR=<…> /DFOLIE_DIR=<…> ^
;            /DTEXT_ICON=<.ico> /DTABELLE_ICON=<.ico> /DFOLIE_ICON=<.ico> /DOUT_FILE=<setup.exe> ^
;            feder-office-setup.nsi

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include "MUI2.nsh"

!define SUITE "Feder Office"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${SUITE}"

Name "${SUITE}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\Feder"
InstallDirRegKey HKCU "Software\Feder\${SUITE}" "InstallDir"
BrandingText "Feder ${APP_VERSION}"

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${SUITE}"
VIAddVersionKey "CompanyName" "Feder"
VIAddVersionKey "FileDescription" "${SUITE} Setup"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "MIT OR Apache-2.0"

!define MUI_ICON "${TEXT_ICON}"
!define MUI_UNICON "${TEXT_ICON}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Dieser Assistent installiert Feder Text, Feder Tabelle und Feder Folie.$\r$\n$\r$\nKlicken Sie auf Weiter, um fortzufahren."

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${TEXT_DIR}\LICENSE-MIT"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "German"

!macro InstallApp NAME DIR EXE ICON
  SetOutPath "$INSTDIR\${NAME}"
  File /r "${DIR}\*.*"
  CreateShortcut "$SMPROGRAMS\Feder\${NAME}.lnk" "$INSTDIR\${NAME}\${EXE}"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${NAME}\${EXE}"
!macroend

!macro RemoveApp NAME
  Delete "$SMPROGRAMS\Feder\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  RMDir /r "$INSTDIR\${NAME}"
!macroend

; Feder: Dateitypen für "Öffnen mit" und Standard-Apps eintragen, ohne Feder zum Standardprogramm
; zu machen (der Standardwert von HKCU\Software\Classes\.<ext> bleibt unberührt).
!macro ProgId ID DESC EXE
  WriteRegStr HKCU "Software\Classes\${ID}" "" "${DESC}"
  WriteRegStr HKCU "Software\Classes\${ID}\DefaultIcon" "" '"${EXE}",0'
  WriteRegStr HKCU "Software\Classes\${ID}\shell\open\command" "" '"${EXE}" "%1"'
!macroend
!macro OpenWith EXT ID APP
  WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithProgids" "${ID}" ""
  WriteRegStr HKCU "Software\${APP}\Capabilities\FileAssociations" "${EXT}" "${ID}"
!macroend
!macro Capabilities APP DESC
  WriteRegStr HKCU "Software\${APP}\Capabilities" "ApplicationName" "${APP}"
  WriteRegStr HKCU "Software\${APP}\Capabilities" "ApplicationDescription" "${DESC}"
  WriteRegStr HKCU "Software\RegisteredApplications" "${APP}" "Software\${APP}\Capabilities"
!macroend
!macro ForgetType EXT ID
  DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "${ID}"
!macroend

Section "Install"
  CreateDirectory "$SMPROGRAMS\Feder"
  !insertmacro InstallApp "Feder Text" "${TEXT_DIR}" "wordcraft.exe" "${TEXT_ICON}"
  !insertmacro InstallApp "Feder Tabelle" "${TABELLE_DIR}" "gridcraft.exe" "${TABELLE_ICON}"
  !insertmacro InstallApp "Feder Folie" "${FOLIE_DIR}" "deckcraft.exe" "${FOLIE_ICON}"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Feder deinstallieren.exe"

  WriteRegStr HKCU "Software\Feder\${SUITE}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${SUITE} (Text, Tabelle, Folie)"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Feder"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\Feder Text\wordcraft.exe,0"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Feder deinstallieren.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1

  ; Dateitypen
  StrCpy $0 "$INSTDIR\Feder Text\wordcraft.exe"
  StrCpy $1 "$INSTDIR\Feder Tabelle\gridcraft.exe"
  StrCpy $2 "$INSTDIR\Feder Folie\deckcraft.exe"
  !insertmacro ProgId "FederText.Document" "Word-Dokument" "$0"
  !insertmacro ProgId "FederText.OpenDocumentText" "OpenDocument-Text" "$0"
  !insertmacro ProgId "FederText.RichText" "Rich-Text-Dokument" "$0"
  !insertmacro ProgId "FederTabelle.Workbook" "Excel-Arbeitsmappe" "$1"
  !insertmacro ProgId "FederTabelle.TextData" "Text mit Trennzeichen" "$1"
  !insertmacro ProgId "FederFolie.Presentation" "PowerPoint-Präsentation" "$2"
  !insertmacro Capabilities "Feder Text" "Textverarbeitung für Word-, OpenDocument- und RTF-Dateien"
  !insertmacro Capabilities "Feder Tabelle" "Tabellenkalkulation für Excel-, CSV- und TSV-Dateien"
  !insertmacro Capabilities "Feder Folie" "Präsentationen für PowerPoint-Dateien"
  !insertmacro OpenWith ".docx" "FederText.Document" "Feder Text"
  !insertmacro OpenWith ".docm" "FederText.Document" "Feder Text"
  !insertmacro OpenWith ".dotx" "FederText.Document" "Feder Text"
  !insertmacro OpenWith ".doc" "FederText.Document" "Feder Text"
  !insertmacro OpenWith ".odt" "FederText.OpenDocumentText" "Feder Text"
  !insertmacro OpenWith ".rtf" "FederText.RichText" "Feder Text"
  !insertmacro OpenWith ".xlsx" "FederTabelle.Workbook" "Feder Tabelle"
  !insertmacro OpenWith ".xlsm" "FederTabelle.Workbook" "Feder Tabelle"
  !insertmacro OpenWith ".ods" "FederTabelle.Workbook" "Feder Tabelle"
  !insertmacro OpenWith ".csv" "FederTabelle.TextData" "Feder Tabelle"
  !insertmacro OpenWith ".tsv" "FederTabelle.TextData" "Feder Tabelle"
  !insertmacro OpenWith ".pptx" "FederFolie.Presentation" "Feder Folie"
  !insertmacro OpenWith ".potx" "FederFolie.Presentation" "Feder Folie"
  !insertmacro OpenWith ".ppsx" "FederFolie.Presentation" "Feder Folie"
  !insertmacro OpenWith ".deckcraft" "FederFolie.Presentation" "Feder Folie"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  !insertmacro RemoveApp "Feder Text"
  !insertmacro RemoveApp "Feder Tabelle"
  !insertmacro RemoveApp "Feder Folie"
  RMDir "$SMPROGRAMS\Feder"
  Delete "$INSTDIR\Feder deinstallieren.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Feder\${SUITE}"
  !insertmacro ForgetType ".docx" "FederText.Document"
  !insertmacro ForgetType ".docm" "FederText.Document"
  !insertmacro ForgetType ".dotx" "FederText.Document"
  !insertmacro ForgetType ".doc" "FederText.Document"
  !insertmacro ForgetType ".odt" "FederText.OpenDocumentText"
  !insertmacro ForgetType ".rtf" "FederText.RichText"
  !insertmacro ForgetType ".xlsx" "FederTabelle.Workbook"
  !insertmacro ForgetType ".xlsm" "FederTabelle.Workbook"
  !insertmacro ForgetType ".ods" "FederTabelle.Workbook"
  !insertmacro ForgetType ".csv" "FederTabelle.TextData"
  !insertmacro ForgetType ".tsv" "FederTabelle.TextData"
  !insertmacro ForgetType ".pptx" "FederFolie.Presentation"
  !insertmacro ForgetType ".potx" "FederFolie.Presentation"
  !insertmacro ForgetType ".ppsx" "FederFolie.Presentation"
  !insertmacro ForgetType ".deckcraft" "FederFolie.Presentation"
  DeleteRegKey HKCU "Software\Classes\FederText.Document"
  DeleteRegKey HKCU "Software\Classes\FederText.OpenDocumentText"
  DeleteRegKey HKCU "Software\Classes\FederText.RichText"
  DeleteRegKey HKCU "Software\Classes\FederTabelle.Workbook"
  DeleteRegKey HKCU "Software\Classes\FederTabelle.TextData"
  DeleteRegKey HKCU "Software\Classes\FederFolie.Presentation"
  DeleteRegKey HKCU "Software\Feder Text\Capabilities"
  DeleteRegKey HKCU "Software\Feder Tabelle\Capabilities"
  DeleteRegKey HKCU "Software\Feder Folie\Capabilities"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Text"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Tabelle"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Folie"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
