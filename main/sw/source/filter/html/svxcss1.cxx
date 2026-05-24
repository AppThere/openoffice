/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


#include <stdlib.h>

#ifndef _SVX_SVXIDS_HRC
#include <svx/svxids.hrc>
#endif
#include <i18npool/mslangid.hxx>
#include <svtools/ctrltool.hxx>
#include <svl/urihelper.hxx>
#include <editeng/udlnitem.hxx>
#include <editeng/adjitem.hxx>
#include <editeng/blnkitem.hxx>
#include <editeng/crsditem.hxx>
#include <editeng/kernitem.hxx>
#include <editeng/lspcitem.hxx>
#include <editeng/fontitem.hxx>
#include <editeng/postitem.hxx>
#include <editeng/colritem.hxx>
#include <editeng/cmapitem.hxx>
#include <editeng/brshitem.hxx>
#include <editeng/wghtitem.hxx>
#include <editeng/fhgtitem.hxx>
#include <editeng/boxitem.hxx>
#include <editeng/ulspitem.hxx>
#include <editeng/lrspitem.hxx>
#include <editeng/langitem.hxx>
#include <svl/itempool.hxx>
#include <editeng/spltitem.hxx>
#include <editeng/widwitem.hxx>
#include <editeng/frmdiritem.hxx>
#include <editeng/orphitem.hxx>
#include <svtools/svparser.hxx>
#include <vcl/svapp.hxx>
#include <vcl/wrkwin.hxx>

#include "css1kywd.hxx"
#include "svxcss1.hxx"

// die Funktionen zum Parsen einer CSS1-Property sind von folgendem Typ:
typedef void (*FnParseCSS1Prop)( const CSS1Expression *pExpr,
								 SfxItemSet& rItemSet,
								 SvxCSS1PropertyInfo& rPropInfo,
								 const SvxCSS1Parser& rParser );

SV_IMPL_PTRARR( CSS1Selectors, CSS1Selector* )


/* */

static CSS1PropertyEnum __READONLY_DATA aFontSizeTable[] =
{
	{ sCSS1_PV_xx_small,   	0					},
	{ sCSS1_PV_x_small,   	1					},
	{ sCSS1_PV_small,   	2					},
	{ sCSS1_PV_medium,   	3					},
	{ sCSS1_PV_large,   	4					},
	{ sCSS1_PV_x_large,   	5					},
	{ sCSS1_PV_xx_large,   	6					},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aFontFamilyTable[] =
{
	{ sCSS1_PV_serif,   	FAMILY_ROMAN		},
	{ sCSS1_PV_sans_serif, 	FAMILY_SWISS		},
	{ sCSS1_PV_cursive,   	FAMILY_SCRIPT		},
	{ sCSS1_PV_fantasy,   	FAMILY_DECORATIVE	},
	{ sCSS1_PV_monospace,  	FAMILY_MODERN		},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aFontWeightTable[] =
{
	{ sCSS1_PV_extra_light,	WEIGHT_NORMAL		}, // WEIGHT_ULTRALIGHT (OBS)
	{ sCSS1_PV_light, 		WEIGHT_NORMAL		}, // WEIGHT_LIGHT (OBSOLETE)
	{ sCSS1_PV_demi_light, 	WEIGHT_NORMAL		}, // WEIGHT_SEMILIGHT (OBS)
	{ sCSS1_PV_medium, 		WEIGHT_NORMAL		}, // WEIGHT_MEDIUM (OBS)
	{ sCSS1_PV_normal, 		WEIGHT_NORMAL		}, // WEIGHT_MEDIUM
	{ sCSS1_PV_demi_bold,	WEIGHT_NORMAL 		}, // WEIGHT_SEMIBOLD (OBS)
	{ sCSS1_PV_bold, 		WEIGHT_BOLD			}, // WEIGHT_BOLD (OBSOLETE)
	{ sCSS1_PV_extra_bold, 	WEIGHT_BOLD			}, // WEIGHT_ULTRABOLD (OBS)
	{ sCSS1_PV_bolder, 		WEIGHT_BOLD			},
	{ sCSS1_PV_lighter, 	WEIGHT_NORMAL		},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aFontStyleTable[] =
{
	{ sCSS1_PV_normal,		ITALIC_NONE			},
	{ sCSS1_PV_italic, 		ITALIC_NORMAL		},
	{ sCSS1_PV_oblique, 	ITALIC_NORMAL		},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aFontVariantTable[] =
{
	{ sCSS1_PV_normal,		SVX_CASEMAP_NOT_MAPPED		},
	{ sCSS1_PV_small_caps, 	SVX_CASEMAP_KAPITAELCHEN	},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aDirectionTable[] =
{
	{ sCSS1_PV_ltr,			FRMDIR_HORI_LEFT_TOP		},
	{ sCSS1_PV_rtl, 		FRMDIR_HORI_RIGHT_TOP		},
	{ sCSS1_PV_inherit, 	FRMDIR_ENVIRONMENT			},
	{ 0,					0					}
};

/* */

static CSS1PropertyEnum __READONLY_DATA aBGRepeatTable[] =
{
	{ sCSS1_PV_repeat,   	GPOS_TILED					},
	{ sCSS1_PV_repeat_x,   	GPOS_TILED					},
	{ sCSS1_PV_repeat_y,   	GPOS_TILED					},
	{ sCSS1_PV_no_repeat,   GPOS_NONE  					},
	{ 0,					0							}
};

static CSS1PropertyEnum __READONLY_DATA aBGHoriPosTable[] =
{
	{ sCSS1_PV_left,   		GPOS_LT					},
	{ sCSS1_PV_center,   	GPOS_MT					},
	{ sCSS1_PV_right,   	GPOS_RT					},
	{ 0,					0				   		}
};

static CSS1PropertyEnum __READONLY_DATA aBGVertPosTable[] =
{
	{ sCSS1_PV_top,   		GPOS_LT					},
	{ sCSS1_PV_middle,   	GPOS_LM					},
	{ sCSS1_PV_bottom,   	GPOS_LB					},
	{ 0,					0				   		}
};

/* */

static CSS1PropertyEnum __READONLY_DATA aTextAlignTable[] =
{
	{ sCSS1_PV_left,		SVX_ADJUST_LEFT		},
	{ sCSS1_PV_center, 		SVX_ADJUST_CENTER	},
	{ sCSS1_PV_right, 		SVX_ADJUST_RIGHT	},
	{ sCSS1_PV_justify, 	SVX_ADJUST_BLOCK	},
	{ 0,					0					}
};

/* */

static CSS1PropertyEnum __READONLY_DATA aBorderWidthTable[] =
{
	{ sCSS1_PV_thin,		0	},	// DEF_LINE_WIDTH_0 / DEF_DOUBLE_LINE0
	{ sCSS1_PV_medium, 		1	},	// DEF_LINE_WIDTH_1 / DEF_DOUBLE_LINE1
	{ sCSS1_PV_thick, 		2	},	// DEF_LINE_WIDTH_2 / DEF_DOUBLE_LINE2
	{ 0,					0	}
};

enum CSS1BorderStyle { CSS1_BS_NONE, CSS1_BS_SINGLE, CSS1_BS_DOUBLE };

static CSS1PropertyEnum __READONLY_DATA aBorderStyleTable[] =
{
	{ sCSS1_PV_none,		CSS1_BS_NONE		},
	{ sCSS1_PV_dotted, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_dashed, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_solid, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_double, 		CSS1_BS_DOUBLE		},
	{ sCSS1_PV_groove, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_ridge, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_inset, 		CSS1_BS_SINGLE		},
	{ sCSS1_PV_outset, 		CSS1_BS_SINGLE		},
	{ 0,					0					}
};

static CSS1PropertyEnum __READONLY_DATA aFloatTable[] =
{
	{ sCSS1_PV_left,	SVX_ADJUST_LEFT			},
	{ sCSS1_PV_right,   SVX_ADJUST_RIGHT		},
	{ sCSS1_PV_none,   	SVX_ADJUST_END			},
	{ 0,				0		  				}
};

static CSS1PropertyEnum __READONLY_DATA aPositionTable[] =
{
	{ sCSS1_PV_absolute,	SVX_CSS1_POS_ABSOLUTE	},
	{ sCSS1_PV_relative,	SVX_CSS1_POS_RELATIVE	},
	{ sCSS1_PV_static,		SVX_CSS1_POS_STATIC		},
	{ 0,					0		  				}
};

// Feature: PrintExt
static CSS1PropertyEnum __READONLY_DATA aSizeTable[] =
{
	{ sCSS1_PV_auto,		SVX_CSS1_STYPE_AUTO			},
	{ sCSS1_PV_landscape,	SVX_CSS1_STYPE_LANDSCAPE	},
	{ sCSS1_PV_portrait,	SVX_CSS1_STYPE_PORTRAIT		},
	{ 0,					0		  					}
};

static CSS1PropertyEnum __READONLY_DATA aPageBreakTable[] =
{
	{ sCSS1_PV_auto,		SVX_CSS1_PBREAK_AUTO		},
	{ sCSS1_PV_always,		SVX_CSS1_PBREAK_ALWAYS		},
	{ sCSS1_PV_avoid,		SVX_CSS1_PBREAK_AVOID		},
	{ sCSS1_PV_left,		SVX_CSS1_PBREAK_LEFT		},
	{ sCSS1_PV_right,		SVX_CSS1_PBREAK_RIGHT		},
	{ 0,					0		  					}
};

// /Feature: PrintExt

/* */

// Ein Eintrag besteht aus vier USHORTs. Der erste ist die Gesamtbreite,
// die anderen sind die 3 Einzelbreiten

#define SBORDER_ENTRY( n ) \
	DEF_LINE_WIDTH_##n, DEF_LINE_WIDTH_##n, 0, 0

#define DBORDER_ENTRY( n ) \
	DEF_DOUBLE_LINE##n##_OUT + DEF_DOUBLE_LINE##n##_IN + \
	DEF_DOUBLE_LINE##n##_DIST, \
	DEF_DOUBLE_LINE##n##_OUT, \
	DEF_DOUBLE_LINE##n##_IN, \
	DEF_DOUBLE_LINE##n##_DIST

#define TDBORDER_ENTRY( n ) \
	DEF_DOUBLE_LINE##n##_OUT, \
	DEF_DOUBLE_LINE##n##_OUT, \
	DEF_DOUBLE_LINE##n##_IN, \
	DEF_DOUBLE_LINE##n##_DIST


static sal_uInt16 __READONLY_DATA aSBorderWidths[] =
{
	SBORDER_ENTRY( 0 ), SBORDER_ENTRY( 1 ), SBORDER_ENTRY( 2 ),
	SBORDER_ENTRY( 3 ), SBORDER_ENTRY( 4 )
};

static sal_uInt16 __READONLY_DATA aDBorderWidths[] =
{
	DBORDER_ENTRY( 0 ),
	DBORDER_ENTRY( 7 ),
	DBORDER_ENTRY( 1 ),
	DBORDER_ENTRY( 8 ),
	DBORDER_ENTRY( 4 ),
	DBORDER_ENTRY( 9 ),
	DBORDER_ENTRY( 3 ),
	DBORDER_ENTRY( 10 ),
	DBORDER_ENTRY( 2 ),
	DBORDER_ENTRY( 5 )
};

static sal_uInt16 __READONLY_DATA aTDBorderWidths[] =
{
	TDBORDER_ENTRY( 7 ), TDBORDER_ENTRY( 8 ), TDBORDER_ENTRY( 9 ),
	TDBORDER_ENTRY( 10 )
};

#undef SBORDER_ENTRY
#undef DBORDER_ENTRY

/* */


void SvxCSS1PropertyInfo::DestroyBorderInfos()
{
	for( sal_uInt16 i=0; i<4; i++ )
	{
		delete aBorderInfos[i];
		aBorderInfos[i] = 0;
	}
}

void SvxCSS1PropertyInfo::Clear()
{
	aId.Erase();
	bTopMargin = bBottomMargin = sal_False;
	bLeftMargin = bRightMargin = bTextIndent = sal_False;
	nLeftMargin = nRightMargin = 0;
	eFloat = SVX_ADJUST_END;

	ePosition = SVX_CSS1_POS_NONE;
	nTopBorderDistance = nBottomBorderDistance =
	nLeftBorderDistance = nRightBorderDistance = USHRT_MAX;
	nLeft = nTop = nWidth = nHeight = 0;
	eLeftType = eTopType = eWidthType = eHeightType = SVX_CSS1_LTYPE_NONE;

// Feature: PrintExt
	eSizeType = SVX_CSS1_STYPE_NONE;
	ePageBreakBefore = SVX_CSS1_PBREAK_NONE;
	ePageBreakAfter = SVX_CSS1_PBREAK_NONE;

	DestroyBorderInfos();
}

void SvxCSS1PropertyInfo::Merge( const SvxCSS1PropertyInfo& rProp )
{
	if( rProp.bTopMargin )
		bTopMargin = sal_True;
	if( rProp.bBottomMargin )
		bBottomMargin = sal_True;

	if( rProp.bLeftMargin )
	{
		bLeftMargin = sal_True;
		nLeftMargin = rProp.nLeftMargin;
	}
	if( rProp.bRightMargin )
	{
		bRightMargin = sal_True;
		if( rProp.aBorderInfos[i] )
		{
			if( aBorderInfos[i] )
				delete aBorderInfos[i];

			aBorderInfos[i] = new SvxCSS1BorderInfo( *rProp.aBorderInfos[i] );
		}
	}

	if( USHRT_MAX != rProp.nTopBorderDistance )
		nTopBorderDistance = rProp.nTopBorderDistance;
	if( USHRT_MAX != rProp.nBottomBorderDistance )
		nBottomBorderDistance = rProp.nBottomBorderDistance;
	if( USHRT_MAX != rProp.nLeftBorderDistance )
		nLeftBorderDistance = rProp.nLeftBorderDistance;
	if( USHRT_MAX != rProp.nRightBorderDistance )
		nRightBorderDistance = rProp.nRightBorderDistance;

	if( rProp.eFloat != SVX_ADJUST_END )
		eFloat = rProp.eFloat;

	if( rProp.ePosition != SVX_CSS1_POS_NONE )
		ePosition = rProp.ePosition;

// Feature: PrintExt
	if( rProp.eSizeType != SVX_CSS1_STYPE_NONE )
	{
		eSizeType = rProp.eSizeType;
		nWidth = rProp.nWidth;
		nHeight = rProp.nHeight;
	}

	if( rProp.ePageBreakBefore != SVX_CSS1_PBREAK_NONE )
		ePageBreakBefore = rProp.ePageBreakBefore;

	if( rProp.ePageBreakAfter != SVX_CSS1_PBREAK_NONE )
		ePageBreakAfter = rProp.ePageBreakAfter;

// /Feature: PrintExt

	if( rProp.eLeftType != SVX_CSS1_LTYPE_NONE )
	{
		eLeftType = rProp.eLeftType;
		nLeft = rProp.nLeft;
	}

	if( rProp.eTopType != SVX_CSS1_LTYPE_NONE )
	{
		eTopType = rProp.eTopType;
		nTop = rProp.nTop;
	}

	if( rProp.eWidthType != SVX_CSS1_LTYPE_NONE )
	{
		eWidthType = rProp.eWidthType;
		nWidth = rProp.nWidth;
	}

	if( rProp.eHeightType != SVX_CSS1_LTYPE_NONE )
	{
		eHeightType = rProp.eHeightType;
		nHeight = rProp.nHeight;
	}
}


void SvxCSS1PropertyInfo::CopyBorderInfo( sal_uInt16 nSrcLine, sal_uInt16 nDstLine,
										  sal_uInt16 nWhat )
{
	SvxCSS1BorderInfo *pSrcInfo = GetBorderInfo( nSrcLine, sal_False );
	if( !pSrcInfo )
		return;

	SvxCSS1BorderInfo *pDstInfo = GetBorderInfo( nDstLine );
	if( (nWhat & SVX_CSS1_BORDERINFO_WIDTH) != 0 )
	{
		pDstInfo->nAbsWidth = pSrcInfo->nAbsWidth;
		pDstInfo->nNamedWidth = pSrcInfo->nNamedWidth;
	}

	if( (nWhat & SVX_CSS1_BORDERINFO_COLOR) != 0 )
		pDstInfo->aColor = pSrcInfo->aColor;

	if( (nWhat & SVX_CSS1_BORDERINFO_STYLE) != 0 )
		pDstInfo->eStyle = pSrcInfo->eStyle;
}

void SvxCSS1PropertyInfo::CopyBorderInfo( sal_uInt16 nCount, sal_uInt16 nWhat )
{
	if( nCount==0 )
	{
		CopyBorderInfo( BOX_LINE_BOTTOM, BOX_LINE_TOP, nWhat );
		CopyBorderInfo( BOX_LINE_TOP, BOX_LINE_LEFT, nWhat );
	}
	if( nCount<=1 )
	{
		CopyBorderInfo( BOX_LINE_LEFT, BOX_LINE_RIGHT, nWhat );
	}
}

void SvxCSS1PropertyInfo::SetBoxItem( SfxItemSet& rItemSet,
									  sal_uInt16 nMinBorderDist,
									  const SvxBoxItem *pDfltItem,
									  sal_Bool bTable )
{

	rItemSet.Put( aBoxItem );

	DestroyBorderInfos();
}


/* */

SvxCSS1MapEntry::SvxCSS1MapEntry( const String& rKey, const SfxItemSet& rItemSet,
								  const SvxCSS1PropertyInfo& rProp ) :
	aKey( rKey ),
	aItemSet( rItemSet ),
	aPropInfo( rProp )
{
	// TODO: ToUpperAscii
	aKey.ToUpperAscii();
}

#if defined( ICC ) || defined( BLC )
sal_Bool operator==( const SvxCSS1MapEntry& rE1, const SvxCSS1MapEntry& rE2 )
{
	return  rE1.aKey==rE2.aKey;
}

sal_Bool operator<( const SvxCSS1MapEntry& rE1,	const SvxCSS1MapEntry& rE2 )
{
	return  rE1.aKey<rE2.aKey;
}
#endif


sal_Bool SvxCSS1Parser::SelectorParsed( const CSS1Selector *pSelector,
									sal_Bool bFirst )
{
	if( bFirst )
	{
		DBG_ASSERT( pSheetItemSet, "Wo ist der Item-Set fuer Style-Sheets?" );

		// Dieses ist der erste Selektor einer Rule, also muessen
		// die bisher geparsten Items auf die Styles verteilt werden
//		pSheetPropInfo->CreateBoxItem( *pSheetItemSet, GetDfltBorderDist() );
		for( sal_uInt16 i=0; i<aSelectors.Count(); i++ )
		{
			StyleParsed( aSelectors[i], *pSheetItemSet, *pSheetPropInfo );
		}
		pSheetItemSet->ClearItem();
		pSheetPropInfo->Clear();

		// und die naechste Rule vorbereiten
		if( aSelectors.Count() )
			aSelectors.DeleteAndDestroy( 0, aSelectors.Count() );
	}

	aSelectors.C40_INSERT( CSS1Selector, pSelector, aSelectors.Count() );

	return sal_False; // den Selektor haben wir gespeichert. Loeschen toedlich!
}


sal_Bool SvxCSS1Parser::DeclarationParsed( const String& rProperty,
									   const CSS1Expression *pExpr )
{
	DBG_ASSERT( pExpr, "DeclarationParsed() ohne Expression" );

	if( !pExpr )
		return sal_True;

	ParseProperty( rProperty, pExpr );

	return sal_True;	// die Deklaration brauchen wir nicht mehr. Loeschen!
}

/* */

SvxCSS1Parser::SvxCSS1Parser( SfxItemPool& rPool, const String& rBaseURL, sal_uInt16 nMinFixLineSp,
							  sal_uInt16 *pWhichIds, sal_uInt16 nWhichIds ) :
	CSS1Parser(),
    sBaseURL( rBaseURL ),
	pSheetItemSet(0),
	pItemSet(0),
	pSearchEntry( 0 ),
	nMinFixLineSpace( nMinFixLineSp ),
	eDfltEnc( RTL_TEXTENCODING_DONTKNOW ),
	nScriptFlags( CSS1_SCRIPT_ALL ),
	bIgnoreFontFamily( sal_False )
{
	// Item-Ids auch initialisieren
	aItemIds.nFont = rPool.GetTrueWhich( SID_ATTR_CHAR_FONT, sal_False );
	aItemIds.nFontCJK = rPool.GetTrueWhich( SID_ATTR_CHAR_CJK_FONT, sal_False );
	aItemIds.nFontCTL = rPool.GetTrueWhich( SID_ATTR_CHAR_CTL_FONT, sal_False );
	aItemIds.nPosture = rPool.GetTrueWhich( SID_ATTR_CHAR_POSTURE, sal_False );
	aItemIds.nPostureCJK = rPool.GetTrueWhich( SID_ATTR_CHAR_CJK_POSTURE, sal_False );
	aItemIds.nPostureCTL = rPool.GetTrueWhich( SID_ATTR_CHAR_CTL_POSTURE, sal_False );
	aItemIds.nWeight = rPool.GetTrueWhich( SID_ATTR_CHAR_WEIGHT, sal_False );
	aItemIds.nWeightCJK = rPool.GetTrueWhich( SID_ATTR_CHAR_CJK_WEIGHT, sal_False );
	delete pSheetItemSet;
	delete pSheetPropInfo;
	delete pSearchEntry;
}


/* */

sal_Bool SvxCSS1Parser::ParseStyleSheet( const String& rIn )
{
	pItemSet = pSheetItemSet;
	pPropInfo = pSheetPropInfo;

	sal_Bool bSuccess = CSS1Parser::ParseStyleSheet( rIn );

	// die bisher geparsten Items auf die Styles verteilt werden
//	pSheetPropInfo->CreateBoxItem( *pSheetItemSet, GetDfltBorderDist() );
	for( sal_uInt16 i=0; i<aSelectors.Count(); i++ )
	{
		StyleParsed( aSelectors[i], *pSheetItemSet, *pSheetPropInfo );
	}

	// und etwas aufrauemen
	if( aSelectors.Count() )
		aSelectors.DeleteAndDestroy( 0, aSelectors.Count() );
	pSheetItemSet->ClearItem();
	pSheetPropInfo->Clear();

	pItemSet = 0;
	pPropInfo = 0;

	return bSuccess;
}

sal_Bool SvxCSS1Parser::ParseStyleOption( const String& rIn,
									  SfxItemSet& rItemSet,
									  SvxCSS1PropertyInfo& rPropInfo )
{
	pItemSet = &rItemSet;
	pPropInfo = &rPropInfo;

	sal_Bool bSuccess = CSS1Parser::ParseStyleOption( rIn );
	rItemSet.ClearItem( aItemIds.nDirection );
//	pPropInfo->CreateBoxItem( *pItemSet, GetDfltBorderDist() );

	pItemSet = 0;
	pPropInfo = 0;

	return bSuccess;
}

/* */

sal_Bool SvxCSS1Parser::GetEnum( const CSS1PropertyEnum *pPropTable,
						  const String &rValue, sal_uInt16& rEnum )
{
	String aValue( rValue );
	aValue.ToLowerAscii();
	while( pPropTable->pName )
	{
		if( !rValue.EqualsIgnoreCaseAscii( pPropTable->pName ) )
			pPropTable++;
		else
			break;
	}

	if( pPropTable->pName )
		rEnum = pPropTable->nEnum;

	return (pPropTable->pName != 0);
}

void SvxCSS1Parser::PixelToTwip( long &rWidth, long &rHeight )
{
	if( Application::GetDefaultDevice() )
	{
		Size aTwipSz( rWidth, rHeight );
		aTwipSz = Application::GetDefaultDevice()->PixelToLogic( aTwipSz,
														  MapMode(MAP_TWIP) );

		rWidth = aTwipSz.Width();
		rHeight = aTwipSz.Height();
	}
}

void SvxCSS1Parser::SetBorderWidth( SvxBorderLine& aBorderLine, sal_uInt16 nWidth,
									sal_Bool bDouble, sal_Bool bTable )
{
	const sal_uInt16 *aWidths;
	sal_uInt16 nSize;
	if( !bDouble )
	{
		aWidths = aSBorderWidths;
		nSize = sizeof( aSBorderWidths );
	}
	else if( bTable )
	{
		aWidths = aTDBorderWidths;
		nSize = sizeof( aTDBorderWidths );
	}
	else
	{
		aWidths = aDBorderWidths;
		nSize = sizeof( aDBorderWidths );
	}

	sal_uInt16 i = (nSize / sizeof(sal_uInt16)) - 4;
	while( i>0 &&
		   nWidth <= ((aWidths[i] + aWidths[i-4]) / 2)	)
	{
		DBG_ASSERT( aWidths[i] > aWidths[i-4],
				"Linienbreiten sind nicht sortiert!" );
		i -= 4;
	}

	aBorderLine.SetOutWidth( aWidths[i+1] );
	aBorderLine.SetInWidth( aWidths[i+2] );
	aBorderLine.SetDistance( aWidths[i+3] );
}

sal_uInt32 SvxCSS1Parser::GetFontHeight( sal_uInt16 nSize ) const
{
	sal_uInt16 nHeight;

	switch( nSize )
	{
	case 0:		nHeight =  8*20;	break;
	case 1:		nHeight = 10*20;	break;
	case 2:		nHeight = 11*20;	break;
	case 3:		nHeight = 12*20;	break;
	case 4:		nHeight = 17*20;	break;
	case 5:		nHeight = 20*20;	break;
	case 6:
	default:	nHeight = 32*20;	break;
	}

	return nHeight;
}



void SvxCSS1Parser::InsertMapEntry( const String& rKey,
									const SfxItemSet& rItemSet,
									const SvxCSS1PropertyInfo& rProp,
									SvxCSS1Map& rMap )
{
	SvxCSS1MapEntry *pEntry = GetMapEntry( rKey, rMap );
	if( pEntry )
	{
		MergeStyles( rItemSet, rProp,
					 pEntry->GetItemSet(), pEntry->GetPropertyInfo(), sal_True );
	}
	else
	{
		rMap.Insert( new SvxCSS1MapEntry( rKey, rItemSet, rProp ) );
	}
}


void SvxCSS1Parser::MergeStyles( const SfxItemSet& rSrcSet,
								 const SvxCSS1PropertyInfo& rSrcInfo,
								 SfxItemSet& rTargetSet,
								 SvxCSS1PropertyInfo& rTargetInfo,
								 sal_Bool bSmart )
{
	if( !bSmart )
	{
		rTargetSet.Put( rSrcSet );
	}
	else
	{
		SvxLRSpaceItem aLRSpace( (const SvxLRSpaceItem&)rTargetSet.Get(aItemIds.nLRSpace) );
		SvxULSpaceItem aULSpace( (const SvxULSpaceItem&)rTargetSet.Get(aItemIds.nULSpace) );
		SvxBoxItem aBox( (const SvxBoxItem&)rTargetSet.Get(aItemIds.nBox) );

		rTargetSet.Put( rSrcSet );

		if( rSrcInfo.bLeftMargin || rSrcInfo.bRightMargin ||
			rSrcInfo.bTextIndent )
		{
			const SvxLRSpaceItem& rNewLRSpace =
				(const SvxLRSpaceItem&)rSrcSet.Get( aItemIds.nLRSpace );

			if( rSrcInfo.bLeftMargin )
				aLRSpace.SetLeft( rNewLRSpace.GetLeft() );
			if( rSrcInfo.bRightMargin )
				aLRSpace.SetRight( rNewLRSpace.GetRight() );
			if( rSrcInfo.bTextIndent )
				aLRSpace.SetTxtFirstLineOfst( rNewLRSpace.GetTxtFirstLineOfst() );

			rTargetSet.Put( aLRSpace );
		}

		if( rSrcInfo.bTopMargin || rSrcInfo.bBottomMargin )
		{
			const SvxULSpaceItem& rNewULSpace =
				(const SvxULSpaceItem&)rSrcSet.Get( aItemIds.nULSpace );
	DBG_ASSERT( pExpr, "kein Ausdruck" );

	sal_uLong nHeight = 0;
	sal_uInt16 nPropHeight = 100;

	switch( pExpr->GetType() )
	{
	case CSS1_LENGTH:
		nHeight = pExpr->GetULength();
		break;
	case CSS1_PIXLENGTH:
		{
			long nPWidth = 0;
			long nPHeight = (long)pExpr->GetNumber();
			SvxCSS1Parser::PixelToTwip( nPWidth, nPHeight );
			nHeight = (sal_uLong)nPHeight;
		}
		break;
//#ifdef PERCENTAGE_POSSIBLE
	case CSS1_PERCENTAGE:
		// nur fuer Drop-Caps!
		nPropHeight = (sal_uInt16)pExpr->GetNumber();
		break;
//#endif
	case CSS1_IDENT:
		{
			sal_uInt16 nSize;
#ifdef PERCENTAGE_POSSIBLE
			const String& rValue = pExpr->GetString();
#endif
			if( SvxCSS1Parser::GetEnum( aFontSizeTable, pExpr->GetString(),
										nSize ) )
			{
				nHeight = rParser.GetFontHeight( nSize );
			}
#ifdef PERCENTAGE_POSSIBLE
			else if( rValue.EqualsIgnoreCaseAscii( sCSS1_PV_larger ) )
			{
				nPropHeight = 150;
			}
			else if( rValue.EqualsIgnoreCaseAscii( sCSS1_PV_smaller ) )
			{
				nPropHeight = 67;
			}
#endif
		}
		break;

	default:
		;
	}

	if( nHeight || nPropHeight!=100 )
	{
		SvxFontHeightItem aFontHeight( nHeight, nPropHeight,
									   aItemIds.nFontHeight );
		if( rParser.IsSetWesternProps() )
			rItemSet.Put( aFontHeight );
		if( rParser.IsSetCJKProps() )
		{
			aFontHeight.SetWhich( aItemIds.nFontHeightCJK );
			rItemSet.Put( aFontHeight );
		}
		if( rParser.IsSetCTLProps() )
		{
			aFontHeight.SetWhich( aItemIds.nFontHeightCTL );
			rItemSet.Put( aFontHeight );
		}
	}
}

/* */


static void ParseCSS1_font_family( const CSS1Expression *pExpr,
								   SfxItemSet &rItemSet,
								   SvxCSS1PropertyInfo& /*rPropInfo*/,
								   const SvxCSS1Parser& rParser )
{
	DBG_ASSERT( pExpr, "kein Ausdruck" );

	String aName, aStyleName, aDfltName;
	FontFamily eFamily = FAMILY_DONTKNOW;
	FontPitch ePitch = PITCH_DONTKNOW;
	rtl_TextEncoding eEnc = rParser.GetDfltEncoding();
	const FontList *pFList = rParser.GetFontList();
	sal_Bool bFirst = sal_True;
	sal_Bool bFound = sal_False;
	while( pExpr && (bFirst || ','==pExpr->GetOp() || !pExpr->GetOp()) )
	{
		CSS1Token eType = pExpr->GetType();
		if( CSS1_IDENT==eType || CSS1_STRING==eType )
		{
			String aIdent( pExpr->GetString() );

			if( CSS1_IDENT==eType )
			{
				// Alle nachfolgenden id's sammeln und mit einem
				// Space getrennt hintendranhaengen
				const CSS1Expression *pNext = pExpr->GetNext();
				while( pNext && !pNext->GetOp() &&
					   CSS1_IDENT==pNext->GetType() )
				{
					(aIdent += ' ') += pNext->GetString();
					pExpr = pNext;
				if( !bFirst )
					aName += ';';
				aName += aIdent;
			}
		}

		pExpr = pExpr->GetNext();
		bFirst = sal_False;
	}

	if( aName.Len() && !rParser.IsIgnoreFontFamily() )
	{
		SvxFontItem aFont( eFamily, aName, aStyleName, ePitch,
					 	   eEnc, aItemIds.nFont );
		if( rParser.IsSetWesternProps() )
			rItemSet.Put( aFont );
		if( rParser.IsSetCJKProps() )
		{
			aFont.SetWhich( aItemIds.nFontCJK );
			rItemSet.Put( aFont );
		}
		if( rParser.IsSetCTLProps() )
		{
			aFont.SetWhich( aItemIds.nFontCTL );
			rItemSet.Put( aFont );
		}
	}
}

/* */


/* */


/* */


/* */



/* */

static void MergeHori( SvxGraphicPosition& ePos, SvxGraphicPosition eHori )
{
	DBG_ASSERT( GPOS_LT==eHori || GPOS_MT==eHori || GPOS_RT==eHori,
				"vertikale Position nicht oben" );

	switch( ePos )
	{
	case GPOS_LT:
	case GPOS_MT:
	case GPOS_RT:
		ePos = eHori;
		break;

	case GPOS_LM:
	case GPOS_MM:
	case GPOS_RM:
		ePos = GPOS_LT==eHori ? GPOS_LM : (GPOS_MT==eHori ? GPOS_MM : GPOS_RM);
		break;

	case GPOS_LB:
	case GPOS_MB:
	case GPOS_RB:
		ePos = GPOS_LT==eHori ? GPOS_LB : (GPOS_MT==eHori ? GPOS_MB : GPOS_RB);
		break;

	default:
		;
	}
}

static void MergeVert( SvxGraphicPosition& ePos, SvxGraphicPosition eVert )
{
				"horizontale Position nicht links" );

	switch( ePos )
	{
	DBG_ASSERT( pExpr, "kein Ausdruck" );

	sal_uInt16 nHeight = 0;
	sal_uInt8 nPropHeight = 0;

	switch( pExpr->GetType() )
	{
	case CSS1_LENGTH:
		nHeight = (sal_uInt16)pExpr->GetULength();
		break;
	case CSS1_PIXLENGTH:
		{
			long nPWidth = 0;
			long nPHeight = (long)pExpr->GetNumber();
			SvxCSS1Parser::PixelToTwip( nPWidth, nPHeight );
			nHeight = (sal_uInt16)nPHeight;
		}
		break;
	case CSS1_PERCENTAGE:
		{
			sal_uInt16 nPHeight = (sal_uInt16)pExpr->GetNumber();
			nPropHeight = nPHeight <= 200 ? (sal_uInt8)nPHeight : 200;
		}
		break;
	case CSS1_NUMBER:
		{
			sal_uInt16 nPHeight = (sal_uInt16)(pExpr->GetNumber() * 100);
			nPropHeight = nPHeight <= 200 ? (sal_uInt8)nPHeight : 200;
		}
		break;
	default:
		;
	}

	if( nHeight )
	{
		if(	nHeight < rParser.GetMinFixLineSpace() )
			nHeight = rParser.GetMinFixLineSpace();
		SvxLineSpacingItem aLSItem( nHeight, aItemIds.nLineSpacing );
		aLSItem.SetLineHeight( nHeight );
        // --> OD 2006-07-26 #138463#
        // interpret <line-height> attribute as minimum line height
        aLSItem.GetLineSpaceRule() = SVX_LINE_SPACE_MIN;
        // <--
		aLSItem.GetInterLineSpaceRule() = SVX_INTER_LINE_SPACE_OFF;
		rItemSet.Put( aLSItem );
	}
	else if( nPropHeight )
	{
		SvxLineSpacingItem aLSItem( nPropHeight, aItemIds.nLineSpacing );
		aLSItem.GetLineSpaceRule() = SVX_LINE_SPACE_AUTO;
	DBG_ASSERT( pExpr, "kein Ausdruck" );

	sal_Bool bSet = sal_False;
	sal_uInt16 nDist = 0;

	switch( pExpr->GetType() )
	{
	case CSS1_LENGTH:
		{
			long nTmp = pExpr->GetSLength();
			if( nTmp < 0 )
				nTmp = 0;
			else if( nTmp > USHRT_MAX-1 )
				nTmp = USHRT_MAX-1;
			nDist = (sal_uInt16)nTmp;
			bSet = sal_True;
		}
		break;
	case CSS1_PIXLENGTH:
		{
			long nPWidth = (long)pExpr->GetNumber();
			long nPHeight = 0;
			if( nPWidth < 0 )
				nPWidth = 0;
		switch( nWhichLine )
		{
		case BOX_LINE_TOP:		rPropInfo.nTopBorderDistance = nDist;	break;
		case BOX_LINE_BOTTOM:	rPropInfo.nBottomBorderDistance = nDist;break;
		case BOX_LINE_LEFT:		rPropInfo.nLeftBorderDistance = nDist;	break;
		case BOX_LINE_RIGHT:	rPropInfo.nRightBorderDistance = nDist;	break;
		}
	}

	return bSet;
}


static void ParseCSS1_border_xxx_width( const CSS1Expression *pExpr,
										SfxItemSet & /*rItemSet*/,
										SvxCSS1PropertyInfo& rPropInfo,
										const SvxCSS1Parser& /*rParser*/,
										sal_uInt16 nWhichLine )
{
	DBG_ASSERT( pExpr, "kein Ausdruck" );

	SvxCSS1BorderInfo *pInfo = rPropInfo.GetBorderInfo( nWhichLine );
	pInfo->nAbsWidth = nWidth;
	pInfo->nNamedWidth = nNWidth;
}

/* */














/* */



/* */



/* */





/* */


// /Feature: PrintExt

/* */






// die Tabelle mit den Zuordnungen
static CSS1PropEntry __FAR_DATA aCSS1PropFnTab[] =
{
static int
#if defined( WNT )
 __cdecl
#endif
#if defined( ICC )
 _Optlink
#endif
}

void SvxCSS1Parser::ParseProperty( const String& rProperty,
								   const CSS1Expression *pExpr )
{
	DBG_ASSERT( pItemSet, "DeclarationParsed() ohne ItemSet" );

	if( !bSortedPropFns )
	{
		(((CSS1PropEntry*)pFound)->pFunc)( pExpr, *pItemSet, *pPropInfo, *this );
	}
}
