-- Sulafat 本地示例网关（Lazer Lua API v1 兼容子集）。
-- 只实现 describe / search / lyrics 的本地空结果；不联网、不申请存储权限。

return {
    call = function(operation, _args)
        if operation == "describe" then
            return {
                description = "Sulafat 示例网关：只返回本地空结果（不联网）",
                providers = {
                    {
                        id = "sulafat_example",
                        name = "Sulafat 示例提供方",
                        capabilities = { "search", "lyrics" },
                    },
                },
            }
        elseif operation == "search" then
            return {
                songs = {},
                albums = {},
                artists = {},
                playlists = {},
            }
        elseif operation == "lyrics" then
            -- Lua 的空 table 跨边界后是空对象 `{}`；宿主对空结果按无数据处理。
            return {}
        end
        error("unsupported operation: " .. tostring(operation))
    end,
}
