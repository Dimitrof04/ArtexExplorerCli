-- ARTEXEXPLORERCLI Lib
local AEClib = require("AEClib")
-- Easy modules
local Color = AEClib.Color
local Config = AEClib.Config

-- ArtexExplorerCli Lua Libiry
-- To view the full documentation, visit https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Config_lua

-- [Your configuration here!!]
-- Customize it however you like!!

-- General
Config.MaxFloat = 2                 -- ex: 1 = 2.1 | 2 = 2.11 | 3 = 2.111
Config.DefaultOpen = 0
Config.Mode = "sys"                 -- sys = system | Linux = / | windows = \
Config.Corner = "+"                 -- +----+ (barra superior)
Config.SelectedFile = ">"               -- * file.exemple
Config.MultiSelected = "+"
Config.ShowKeys = 1                 -- 0 = Hide | 1 = ShowA
Config.BarFill = "█"
Config.BarEmpty = "░"
Config.BarWidth = 8
Config.Language = "enus"
Config.DPS = 60                     -- min 30 | recomendado max 240 | max 999
Config.AutoRefresh = 500            -- ms; 0 = desligado
Config.TerminalTransparency = 1
Config.ClosePath = 0                -- 0 = false | 1 = true
Config.InlineMode = 1               -- Ghost Text / Inline Suggestions (efeito do fish)
Config.SuggestionsMenu = 1          -- IntelliSense / Popup Menu (TAB)
Config.Cache = 1                    -- 0 = não usa a pasta Cache | 1 = usa (histórico das sugestões)
Config.ArtexColorOutput = 0         -- usa a cor do Artex em vez de colorido no terminal

-- TopBar
Config.TopBar.Left = "{path}"
--Config.TopBar.Center = ""                 -- descomente para ativar o centro
Config.TopBar.Right = "{selected}/{total}"

-- BottomBar
--Config.BottomBar.Left = ""
--Config.BottomBar.Center = ""
Config.BottomBar.Right = "{OS} | {version}"

-- Normal
Config.Unselected.Background = Color.GetHex(0x000000)
Config.Unselected.TextColor = Color.GetHex(0xFFFFFF)

-- Selected
Config.Selected.Background = Color.GetHex(0xFFFFFF)
Config.Selected.TextColor = Color.GetHex(0x000000)

-- Disk
Config.DiskFormat = "{label} {path} <R> {free}/{total}"

-- File
Config.FileFormat = "{Fname} <R> {type} {size} {date} {$Intens + Intens} {bar}{%%}"