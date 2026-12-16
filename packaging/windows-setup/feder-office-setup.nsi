; HINWEIS: Wird seit 16.12.2026 nicht mehr gebaut, ersetzt durch packaging/feder-setup (eigener Installer).
; Gemeinsamer Windows-Installer (setup.exe) für alle Feder-Apps, gebaut mit NSIS.
; Installiert für den aktuellen Benutzer (keine Admin-Rechte) Feder Text, Feder Tabelle,
; Feder Folie und Feder Leser nach %LOCALAPPDATA%\Programs\Feder\<App>, legt für jede App eine Startmenü- und
; Desktop-Verknüpfung an und trägt „Feder Office“ unter „Apps & Features“ zum Deinstallieren ein.
;
; Aufruf (alle Werte Pflicht):
;   makensis /DAPP_VERSION=1.0.7 /DTEXT_DIR=<portabler Ordner> /DTABELLE_DIR=<…> /DFOLIE_DIR=<…> ^
;            /DLESER_DIR=<…> /DTEXT_ICON=<.ico> /DTABELLE_ICON=<.ico> /DFOLIE_ICON=<.ico> ^
;            /DLESER_ICON=<.ico> /DDOCICON_DIR=<packaging\dateisymbole> /DNEU_DIR=<packaging\neue-dateien> /DOUT_FILE=<setup.exe> ^
;            feder-office-setup.nsi

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include "MUI2.nsh"
!include "LogicLib.nsh"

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
!define MUI_WELCOMEPAGE_TEXT "Dieser Assistent installiert Feder Text, Feder Tabelle, Feder Folie und Feder Leser.$\r$\n$\r$\nKlicken Sie auf Weiter, um fortzufahren."

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${TEXT_DIR}\LICENSE-MIT"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "German"

; Ordner mit den Dateisymbolen (packaging/dateisymbole); der Build gibt ihn als absoluten Pfad mit.
!ifndef DOCICON_DIR
  !define DOCICON_DIR "${__FILEDIR__}\..\dateisymbole"
!endif

; Ordner mit den leeren Vorlagen für Explorer „Neu“ (packaging/neue-dateien).
!ifndef NEU_DIR
  !define NEU_DIR "${__FILEDIR__}\..\neue-dateien"
!endif

!macro InstallApp NAME DIR EXE ICON DOCICON
  SetOutPath "$INSTDIR\${NAME}"
  File /r "${DIR}\*.*"
  ; Dateisymbol (DIN-A-Blatt mit App-Symbol) für Dokumente dieser App
  File "/oname=dokument.ico" "${DOCICON_DIR}\${DOCICON}-dokument.ico"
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
!macro ProgId ID DESC EXE DOCICON
  WriteRegStr HKCU "Software\Classes\${ID}" "" "${DESC}"
  WriteRegStr HKCU "Software\Classes\${ID}\DefaultIcon" "" '"${DOCICON}",0'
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
; Symbol auch dann, wenn Windows die Datei über „Öffnen mit → andere App wählen“ an die exe
; gebunden hat (Zuordnung Applications\<exe> statt unserer ProgId).
!macro AppIcon EXE ICON
  WriteRegStr HKCU "Software\Classes\Applications\${EXE}\DefaultIcon" "" '"${ICON}",0'
!macroend
; Explorer „Neu“: leere Vorlage. Hat die Endung noch kein Programm, wird Feder ihr Standard-Typ
; (Windows zeigt „Neu“ nur für Endungen mit ProgId); eine eigene Wahl (UserChoice) bleibt gültig.
!macro ShellNew EXT ID FILE
  ReadRegStr $5 HKCR "${EXT}" ""
  ${If} $5 == ""
    WriteRegStr HKCU "Software\Classes\${EXT}" "" "${ID}"
    WriteRegStr HKCU "Software\Feder\${SUITE}" "Typ${EXT}" "1"
    StrCpy $5 "${ID}"
  ${EndIf}
  ${If} $5 == "${ID}"
    WriteRegStr HKCU "Software\Classes\${EXT}\ShellNew" "FileName" "${FILE}"
  ${EndIf}
  WriteRegStr HKCU "Software\Classes\${EXT}\${ID}\ShellNew" "FileName" "${FILE}"
!macroend
!macro ForgetShellNew EXT ID
  DeleteRegKey HKCU "Software\Classes\${EXT}\${ID}"
  ReadRegStr $5 HKCU "Software\Feder\${SUITE}" "Typ${EXT}"
  ReadRegStr $6 HKCU "Software\Classes\${EXT}" ""
  ${If} $5 == "1"
  ${AndIf} $6 == "${ID}"
    DeleteRegValue HKCU "Software\Classes\${EXT}" ""
    DeleteRegKey HKCU "Software\Classes\${EXT}\ShellNew"
  ${EndIf}
!macroend
!macro ForgetType EXT ID
  DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "${ID}"
!macroend

Section "Install"
  CreateDirectory "$SMPROGRAMS\Feder"
  !insertmacro InstallApp "Feder Text" "${TEXT_DIR}" "wordcraft.exe" "${TEXT_ICON}" "feder-text"
  !insertmacro InstallApp "Feder Tabelle" "${TABELLE_DIR}" "gridcraft.exe" "${TABELLE_ICON}" "feder-tabelle"
  !insertmacro InstallApp "Feder Folie" "${FOLIE_DIR}" "deckcraft.exe" "${FOLIE_ICON}" "feder-folie"
  !insertmacro InstallApp "Feder Leser" "${LESER_DIR}" "pdfcraft.exe" "${LESER_ICON}" "feder-leser"
  ; Leere Vorlagen für Explorer „Neu“
  SetOutPath "$INSTDIR\Feder Text"
  File "/oname=neu.docx" "${NEU_DIR}\leer.docx"
  SetOutPath "$INSTDIR\Feder Tabelle"
  File "/oname=neu.xlsx" "${NEU_DIR}\leer.xlsx"
  SetOutPath "$INSTDIR\Feder Folie"
  File "/oname=neu.pptx" "${NEU_DIR}\leer.pptx"
  ; Installiert, nicht tragbar: Einstellungen gehören nach %APPDATA%, nicht neben das Programm.
  Delete "$INSTDIR\Feder Leser\portable.txt"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Feder deinstallieren.exe"

  WriteRegStr HKCU "Software\Feder\${SUITE}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${SUITE} (Text, Tabelle, Folie, Leser)"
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
  StrCpy $3 "$INSTDIR\Feder Leser\pdfcraft.exe"
  !insertmacro ProgId "FederText.Document" "Word-Dokument" "$0" "$INSTDIR\Feder Text\dokument.ico"
  !insertmacro ProgId "FederText.OpenDocumentText" "OpenDocument-Text" "$0" "$INSTDIR\Feder Text\dokument.ico"
  !insertmacro ProgId "FederText.RichText" "Rich-Text-Dokument" "$0" "$INSTDIR\Feder Text\dokument.ico"
  !insertmacro ProgId "FederTabelle.Workbook" "Excel-Arbeitsmappe" "$1" "$INSTDIR\Feder Tabelle\dokument.ico"
  !insertmacro ProgId "FederTabelle.TextData" "Text mit Trennzeichen" "$1" "$INSTDIR\Feder Tabelle\dokument.ico"
  !insertmacro ProgId "FederFolie.Presentation" "PowerPoint-Präsentation" "$2" "$INSTDIR\Feder Folie\dokument.ico"
  !insertmacro ProgId "FederLeser.Document" "PDF-Dokument" "$3" "$INSTDIR\Feder Leser\dokument.ico"
  !insertmacro AppIcon "wordcraft.exe" "$INSTDIR\Feder Text\dokument.ico"
  !insertmacro AppIcon "gridcraft.exe" "$INSTDIR\Feder Tabelle\dokument.ico"
  !insertmacro AppIcon "deckcraft.exe" "$INSTDIR\Feder Folie\dokument.ico"
  !insertmacro AppIcon "pdfcraft.exe" "$INSTDIR\Feder Leser\dokument.ico"
  !insertmacro Capabilities "Feder Text" "Textverarbeitung für Word-, OpenDocument- und RTF-Dateien"
  !insertmacro Capabilities "Feder Tabelle" "Tabellenkalkulation für Excel-, CSV- und TSV-Dateien"
  !insertmacro Capabilities "Feder Folie" "Präsentationen für PowerPoint-Dateien"
  !insertmacro Capabilities "Feder Leser" "PDFs lesen, markieren, ausfüllen und unterschreiben"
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
  !insertmacro OpenWith ".pdf" "FederLeser.Document" "Feder Leser"
  !insertmacro ShellNew ".docx" "FederText.Document" "$INSTDIR\Feder Text\neu.docx"
  !insertmacro ShellNew ".xlsx" "FederTabelle.Workbook" "$INSTDIR\Feder Tabelle\neu.xlsx"
  !insertmacro ShellNew ".pptx" "FederFolie.Presentation" "$INSTDIR\Feder Folie\neu.pptx"
  ; Feder Leser ist das Standardprogramm für PDFs (Lias Wunsch, ohne Nachfrage). Windows 10/11
  ; lässt eine vom Benutzer bestätigte Wahl (UserChoice) gelten; ohne sie gilt dieser Eintrag.
  ReadRegStr $4 HKCU "Software\Classes\.pdf" ""
  StrCmp $4 "FederLeser.Document" +2 0
  WriteRegStr HKCU "Software\Feder\${SUITE}" "PdfBefore" "$4"
  WriteRegStr HKCU "Software\Classes\.pdf" "" "FederLeser.Document"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  !insertmacro RemoveApp "Feder Text"
  !insertmacro RemoveApp "Feder Tabelle"
  !insertmacro RemoveApp "Feder Folie"
  !insertmacro RemoveApp "Feder Leser"
  RMDir "$SMPROGRAMS\Feder"
  Delete "$INSTDIR\Feder deinstallieren.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  !insertmacro ForgetShellNew ".docx" "FederText.Document"
  !insertmacro ForgetShellNew ".xlsx" "FederTabelle.Workbook"
  !insertmacro ForgetShellNew ".pptx" "FederFolie.Presentation"
  DeleteRegKey HKCU "Software\Classes\Applications\wordcraft.exe\DefaultIcon"
  DeleteRegKey HKCU "Software\Classes\Applications\gridcraft.exe\DefaultIcon"
  DeleteRegKey HKCU "Software\Classes\Applications\deckcraft.exe\DefaultIcon"
  DeleteRegKey HKCU "Software\Classes\Applications\pdfcraft.exe\DefaultIcon"
  ; PDFs wieder dem Programm von vorher geben.
  ReadRegStr $4 HKCU "Software\Classes\.pdf" ""
  ReadRegStr $5 HKCU "Software\Feder\${SUITE}" "PdfBefore"
  StrCmp $4 "FederLeser.Document" 0 pdf_done
  StrCmp $5 "" 0 pdf_restore
  DeleteRegValue HKCU "Software\Classes\.pdf" ""
  Goto pdf_done
  pdf_restore:
  WriteRegStr HKCU "Software\Classes\.pdf" "" "$5"
  pdf_done:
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
  !insertmacro ForgetType ".pdf" "FederLeser.Document"
  DeleteRegKey HKCU "Software\Classes\FederText.Document"
  DeleteRegKey HKCU "Software\Classes\FederText.OpenDocumentText"
  DeleteRegKey HKCU "Software\Classes\FederText.RichText"
  DeleteRegKey HKCU "Software\Classes\FederTabelle.Workbook"
  DeleteRegKey HKCU "Software\Classes\FederTabelle.TextData"
  DeleteRegKey HKCU "Software\Classes\FederFolie.Presentation"
  DeleteRegKey HKCU "Software\Classes\FederLeser.Document"
  DeleteRegKey HKCU "Software\Feder Text\Capabilities"
  DeleteRegKey HKCU "Software\Feder Tabelle\Capabilities"
  DeleteRegKey HKCU "Software\Feder Folie\Capabilities"
  DeleteRegKey HKCU "Software\Feder Leser\Capabilities"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Text"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Tabelle"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Folie"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Feder Leser"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
