_G.LRCGALLERY_SESSION_ID = nil

return function(doneFunction, progressFunction)
    _G.LRCGALLERY_SESSION_ID = nil
    if doneFunction then
        doneFunction()
    end
end
